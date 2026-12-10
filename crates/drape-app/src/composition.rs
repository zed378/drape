//! R0-09 typed lifecycle composition; logging stays queued until R1-05 adds its sink.
use crate::Command;
use crate::config_runtime::LoadOutcome;
use crate::lifecycle::{Effect, Event, FlushFailure, Lifecycle, RestoreOutcome};
use drape_infrastructure::logging::{EventCode, LogOutcome, LogQueue, RedactedLogEvent};

const GENERATION: u64 = 1;

pub(crate) trait Effects {
    fn acquire_owner(&mut self) -> Result<bool, ()>;
    fn load_config(&mut self) -> LoadOutcome;
    fn duplicate_notice(&mut self);
    fn run_ui(&mut self) -> Result<(), ()>;
    fn suspend_rehide(&mut self);
    fn restore_desktop(&mut self) -> Result<(), ()>;
    fn native_icon_visibility(&self) -> bool;
    fn flush_config(&mut self) -> Result<(), FlushFailure>;
    fn flush_log<const N: usize>(&mut self, logs: &mut LogQueue<N>) -> Result<(), FlushFailure>;
    fn log_overflow(&mut self);
}

pub(crate) fn run<E: Effects, const N: usize>(
    command: Command,
    effects: &mut E,
    logs: &mut LogQueue<N>,
) -> u8 {
    let mut lifecycle = Lifecycle::new(GENERATION);
    let mut state = State {
        force_restore: command == Command::Restore,
        ..State::default()
    };
    match command {
        Command::Run => dispatch(&mut lifecycle, Event::Start, effects, logs, &mut state),
        Command::Restore => dispatch(
            &mut lifecycle,
            Event::RestoreRequest,
            effects,
            logs,
            &mut state,
        ),
        Command::Help => return 0,
    }

    if state.duplicate {
        return 2;
    }
    if state.exit.is_some() {
        return state.exit.unwrap_or(2);
    }
    if command == Command::Run {
        let outcome = match effects.load_config() {
            LoadOutcome::SafeDefault | LoadOutcome::Loaded => LogOutcome::Succeeded,
            LoadOutcome::ReadOnly => LogOutcome::Pending,
            LoadOutcome::Degraded => LogOutcome::Failed,
        };
        let _ = queue_log(EventCode::Logging, outcome, logs, effects);
        if effects.run_ui().is_err() {
            state.startup_failed = true;
        }
    }
    dispatch(&mut lifecycle, Event::Shutdown, effects, logs, &mut state);
    if state.duplicate {
        2
    } else {
        state.exit.unwrap_or(2)
    }
}

#[derive(Default)]
struct State {
    duplicate: bool,
    force_restore: bool,
    startup_failed: bool,
    exit: Option<u8>,
}

fn dispatch<E: Effects, const N: usize>(
    lifecycle: &mut Lifecycle,
    event: Event,
    effects: &mut E,
    logs: &mut LogQueue<N>,
    state: &mut State,
) {
    let _ = log_event(event, logs, effects);
    for effect in lifecycle.handle(GENERATION, event) {
        match effect {
            Effect::CheckOwner => match effects.acquire_owner() {
                Ok(true) => dispatch(lifecycle, Event::OwnerAcquired, effects, logs, state),
                Ok(false) => dispatch(
                    lifecycle,
                    Event::DuplicateInstanceDetected,
                    effects,
                    logs,
                    state,
                ),
                Err(()) => state.exit = Some(2),
            },
            Effect::SignalOwner(_) => {
                effects.duplicate_notice();
                state.duplicate = true;
            }
            Effect::SuspendRehide => effects.suspend_rehide(),
            Effect::RequestRestore => {
                // Icons remain visible in this build, so no native mutation needs recovery.
                // Until that invariant changes, a normal exit is verified Complete. If
                // visibility is ever enabled before a recovery adapter exists, fail Pending.
                let recovery_required = state.force_restore || effects.native_icon_visibility();
                let restored = !recovery_required || effects.restore_desktop().is_ok();
                let outcome = if restored {
                    RestoreOutcome::Complete
                } else {
                    RestoreOutcome::Pending
                };
                dispatch(
                    lifecycle,
                    Event::RestoreFinished(outcome),
                    effects,
                    logs,
                    state,
                );
            }
            Effect::FlushConfig => {
                let result = effects.flush_config();
                dispatch(
                    lifecycle,
                    Event::ConfigFlushed(result),
                    effects,
                    logs,
                    state,
                );
            }
            Effect::FlushLog => {
                let result = effects.flush_log(logs);
                dispatch(lifecycle, Event::LogFlushed(result), effects, logs, state);
            }
            Effect::Exit(code) => {
                state.exit = Some(if code == 0 && state.startup_failed {
                    1
                } else {
                    code
                });
            }
        }
    }
}

fn log_event<E: Effects, const N: usize>(
    event: Event,
    logs: &mut LogQueue<N>,
    effects: &mut E,
) -> Result<(), ()> {
    let (code, outcome) = match event {
        Event::Start => (EventCode::Startup, LogOutcome::Pending),
        Event::OwnerAcquired => (EventCode::Startup, LogOutcome::Succeeded),
        Event::DuplicateInstanceDetected => (EventCode::Startup, LogOutcome::Failed),
        Event::RestoreRequest | Event::Shutdown | Event::GuardLost => {
            (EventCode::Recovery, LogOutcome::Pending)
        }
        Event::RestoreFinished(RestoreOutcome::Complete) => {
            (EventCode::Recovery, LogOutcome::Succeeded)
        }
        Event::RestoreFinished(RestoreOutcome::Pending) => {
            (EventCode::Recovery, LogOutcome::Pending)
        }
        Event::GuardReadiness(_) => (EventCode::Recovery, LogOutcome::Pending),
        Event::ConfigFlushed(Ok(())) | Event::LogFlushed(Ok(())) => {
            (EventCode::Logging, LogOutcome::Succeeded)
        }
        Event::ConfigFlushed(Err(_)) | Event::LogFlushed(Err(_)) => {
            (EventCode::Logging, LogOutcome::Failed)
        }
    };
    queue_log(code, outcome, logs, effects)
}

fn queue_log<E: Effects, const N: usize>(
    code: EventCode,
    outcome: LogOutcome,
    logs: &mut LogQueue<N>,
    effects: &mut E,
) -> Result<(), ()> {
    match RedactedLogEvent::new(code, outcome, &[]) {
        Ok(entry) => match logs.push(entry) {
            Ok(()) => Ok(()),
            Err(_) => {
                effects.log_overflow();
                Err(())
            }
        },
        Err(_) => unreachable!("empty redacted event has no oversized fields"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use drape_infrastructure::logging::{EventCode, LogOutcome, LogQueue};

    #[derive(Debug, PartialEq, Eq)]
    enum Call {
        Acquire,
        Load,
        Duplicate,
        Ui,
        Suspend,
        Restore,
        Config,
        Log,
        Overflow,
    }

    #[derive(Default)]
    struct FakeEffects {
        calls: Vec<Call>,
        duplicate: bool,
        owner_failed: bool,
        ui_failed: bool,
        flush_failed: bool,
        icon_visibility: bool,
    }

    impl Effects for FakeEffects {
        fn load_config(&mut self) -> LoadOutcome {
            self.calls.push(Call::Load);
            LoadOutcome::SafeDefault
        }

        fn acquire_owner(&mut self) -> Result<bool, ()> {
            self.calls.push(Call::Acquire);
            if self.owner_failed {
                Err(())
            } else {
                Ok(!self.duplicate)
            }
        }

        fn native_icon_visibility(&self) -> bool {
            self.icon_visibility
        }

        fn duplicate_notice(&mut self) {
            self.calls.push(Call::Duplicate);
        }

        fn run_ui(&mut self) -> Result<(), ()> {
            self.calls.push(Call::Ui);
            if self.ui_failed { Err(()) } else { Ok(()) }
        }

        fn suspend_rehide(&mut self) {
            self.calls.push(Call::Suspend);
        }

        fn restore_desktop(&mut self) -> Result<(), ()> {
            self.calls.push(Call::Restore);
            Err(())
        }

        fn flush_config(&mut self) -> Result<(), FlushFailure> {
            self.calls.push(Call::Config);
            if self.flush_failed {
                Err(FlushFailure)
            } else {
                Ok(())
            }
        }

        fn flush_log<const N: usize>(
            &mut self,
            _logs: &mut LogQueue<N>,
        ) -> Result<(), FlushFailure> {
            self.calls.push(Call::Log);
            if self.flush_failed {
                Err(FlushFailure)
            } else {
                Ok(())
            }
        }

        fn log_overflow(&mut self) {
            self.calls.push(Call::Overflow);
        }
    }

    #[test]
    fn restore_cli_never_loads_config() {
        let mut fake = FakeEffects::default();
        run(Command::Restore, &mut fake, &mut LogQueue::<32>::new());
        assert!(!fake.calls.contains(&Call::Load));
    }

    #[test]
    fn duplicate_instance_never_loads_config() {
        for command in [Command::Run, Command::Restore] {
            let mut fake = FakeEffects {
                duplicate: true,
                ..Default::default()
            };
            run(command, &mut fake, &mut LogQueue::<32>::new());
            assert_eq!(fake.calls, [Call::Acquire, Call::Duplicate]);
        }
    }

    #[test]
    fn config_load_happens_after_owner_acquired_and_before_ui() {
        let mut fake = FakeEffects::default();
        assert_eq!(run(Command::Run, &mut fake, &mut LogQueue::<32>::new()), 0);
        assert_eq!(&fake.calls[..3], [Call::Acquire, Call::Load, Call::Ui]);
    }

    #[test]
    fn restore_cli_routes_before_renderer_initialization() {
        let command = crate::parse_command(&["--restore-desktop".into()]).unwrap();
        let mut fake = FakeEffects::default();
        assert_eq!(run(command, &mut fake, &mut LogQueue::<32>::new()), 2);
        assert_eq!(
            fake.calls,
            [
                Call::Acquire,
                Call::Suspend,
                Call::Restore,
                Call::Config,
                Call::Log
            ]
        );
    }

    #[test]
    fn duplicate_instance_exits_without_ui_or_recovery() {
        for command in [crate::Command::Run, crate::Command::Restore] {
            let mut fake = FakeEffects {
                duplicate: true,
                ..Default::default()
            };
            assert_eq!(run(command, &mut fake, &mut LogQueue::<32>::new()), 2);
            assert_eq!(fake.calls, [Call::Acquire, Call::Duplicate]);
        }
    }

    #[test]
    fn normal_run_shuts_down_with_restore_before_flushes() {
        for (ui_failed, flush_failed, expected) in
            [(false, false, 0), (true, false, 1), (false, true, 1)]
        {
            let mut fake = FakeEffects {
                ui_failed,
                flush_failed,
                ..Default::default()
            };
            assert_eq!(
                run(crate::Command::Run, &mut fake, &mut LogQueue::<32>::new()),
                expected
            );
            assert_eq!(
                fake.calls,
                [
                    Call::Acquire,
                    Call::Load,
                    Call::Ui,
                    Call::Suspend,
                    Call::Config,
                    Call::Log
                ]
            );
        }
        let mut fake = FakeEffects {
            owner_failed: true,
            ..Default::default()
        };
        assert_eq!(
            run(crate::Command::Run, &mut fake, &mut LogQueue::<32>::new()),
            2
        );
        assert_eq!(fake.calls, [Call::Acquire]);
    }

    #[test]
    fn restore_pending_when_icons_may_be_hidden_yields_failure_exit() {
        let mut fake = FakeEffects {
            flush_failed: false,
            icon_visibility: true,
            ..Default::default()
        };
        assert_eq!(
            run(crate::Command::Run, &mut fake, &mut LogQueue::<32>::new()),
            2
        );
        assert_eq!(
            fake.calls,
            [
                Call::Acquire,
                Call::Load,
                Call::Ui,
                Call::Suspend,
                Call::Restore,
                Call::Config,
                Call::Log
            ]
        );
    }

    #[test]
    fn lifecycle_events_are_logged_redacted_and_bounded() {
        let mut fake = FakeEffects::default();
        let mut queue = LogQueue::<2>::new();
        assert_eq!(run(crate::Command::Run, &mut fake, &mut queue), 0);
        let first = queue.pop().unwrap();
        let second = queue.pop().unwrap();
        assert_eq!(first.code(), EventCode::Startup);
        assert_eq!(first.outcome(), LogOutcome::Pending);
        assert_eq!(second.code(), EventCode::Startup);
        assert_eq!(second.outcome(), LogOutcome::Succeeded);
        assert!(first.counters().is_empty());
        assert!(second.counters().is_empty());
        assert_eq!(queue.pop(), None);
        assert!(fake.calls.contains(&Call::Overflow));
        assert!(fake.calls.contains(&Call::Suspend));
        assert!(fake.calls.contains(&Call::Log));
        let mut empty = LogQueue::<0>::new();
        fake.icon_visibility = true;
        assert_eq!(run(crate::Command::Run, &mut fake, &mut empty), 2);
        assert_eq!(empty.pop(), None);
    }
}
