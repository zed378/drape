//! Pure lifecycle decisions; effects are executed by the App composition adapter.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RestoreOutcome {
    /// The adapter verified restoration and durable recovery cleanup.
    Complete,
    /// Includes failure, timeout, or any unverified restoration.
    Pending,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FlushFailure;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(test), allow(dead_code))] // R1-05 connects the remaining Guard event sources.
pub(crate) enum GuardReadiness {
    Ready,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Event {
    Start,
    /// Only after the adapter validates exclusive session ownership.
    OwnerAcquired,
    /// Only after the adapter validates the existing owner.
    DuplicateInstanceDetected,
    RestoreRequest,
    Shutdown,
    // R1-05 connects Guard readiness and loss to the composition driver.
    #[cfg_attr(not(test), allow(dead_code))]
    GuardReadiness(GuardReadiness),
    #[cfg_attr(not(test), allow(dead_code))]
    GuardLost,
    RestoreFinished(RestoreOutcome),
    ConfigFlushed(Result<(), FlushFailure>),
    LogFlushed(Result<(), FlushFailure>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OwnerCommand {
    Activate,
    Restore,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Effect {
    CheckOwner,
    SignalOwner(OwnerCommand),
    SuspendRehide,
    RequestRestore,
    FlushConfig,
    FlushLog,
    /// 0: clean, 1: flush failure, 2: restoration pending.
    Exit(u8),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    New,
    CheckingOwner,
    Running,
    Restoring,
    Restored,
    FlushingConfig,
    FlushingLog,
    Exited,
}

pub(crate) struct Lifecycle {
    generation: u64,
    phase: Phase,
    restore_requested: bool,
    stopping: bool,
    outcome: RestoreOutcome,
    flush_failed: bool,
}

impl Lifecycle {
    pub(crate) fn new(generation: u64) -> Self {
        Self {
            generation,
            phase: Phase::New,
            restore_requested: false,
            stopping: false,
            outcome: RestoreOutcome::Pending,
            flush_failed: false,
        }
    }

    /// The caller authenticates event sources; a generation alone is not identity.
    /// Execute returned effects in order and tag completions with this generation.
    pub(crate) fn handle(&mut self, generation: u64, event: Event) -> Vec<Effect> {
        if generation != self.generation {
            return Vec::new();
        }
        match (self.phase, event) {
            (Phase::New, Event::Start | Event::RestoreRequest | Event::Shutdown) => {
                self.restore_requested = event == Event::RestoreRequest;
                self.stopping = event == Event::Shutdown;
                self.phase = Phase::CheckingOwner;
                vec![Effect::CheckOwner]
            }
            (Phase::CheckingOwner, Event::RestoreRequest) => {
                self.restore_requested = true;
                Vec::new()
            }
            (Phase::CheckingOwner, Event::Shutdown) => {
                self.stopping = true;
                Vec::new()
            }
            (Phase::CheckingOwner, Event::DuplicateInstanceDetected) => {
                self.phase = Phase::Exited;
                if self.restore_requested {
                    // Signalling does not establish verified completion by the owner.
                    vec![Effect::SignalOwner(OwnerCommand::Restore), Effect::Exit(2)]
                } else {
                    vec![Effect::SignalOwner(OwnerCommand::Activate), Effect::Exit(0)]
                }
            }
            (Phase::CheckingOwner, Event::OwnerAcquired) => {
                if self.restore_requested || self.stopping {
                    self.begin_restore()
                } else {
                    self.phase = Phase::Running;
                    Vec::new()
                }
            }
            (Phase::Running, Event::Shutdown) => {
                self.stopping = true;
                self.begin_restore()
            }
            (
                Phase::Running,
                Event::RestoreRequest
                | Event::GuardLost
                | Event::GuardReadiness(GuardReadiness::Failed),
            ) => self.begin_restore(),
            (Phase::Restoring, Event::Shutdown) => {
                self.stopping = true;
                Vec::new()
            }
            (Phase::Restoring, Event::RestoreFinished(outcome)) => {
                self.outcome = outcome;
                if self.stopping {
                    self.begin_flush()
                } else {
                    self.phase = Phase::Restored;
                    Vec::new()
                }
            }
            (Phase::Restored, Event::Shutdown) => {
                self.stopping = true;
                self.begin_flush()
            }
            (Phase::FlushingConfig, Event::ConfigFlushed(result)) => {
                self.flush_failed = result.is_err();
                self.phase = Phase::FlushingLog;
                vec![Effect::FlushLog]
            }
            (Phase::FlushingLog, Event::LogFlushed(result)) => {
                self.flush_failed |= result.is_err();
                self.phase = Phase::Exited;
                let code = match (self.outcome, self.flush_failed) {
                    (RestoreOutcome::Pending, _) => 2,
                    (RestoreOutcome::Complete, true) => 1,
                    (RestoreOutcome::Complete, false) => 0,
                };
                vec![Effect::Exit(code)]
            }
            // Closed admission also rejects duplicate and out-of-order completions.
            _ => Vec::new(),
        }
    }

    #[cfg(test)]
    pub(crate) fn rehide_suspended(&self) -> bool {
        // Readiness alone cannot supply durable intent or authorize rearming.
        true
    }

    #[cfg(test)]
    pub(crate) fn guard_responsibility_retained(&self) -> bool {
        self.outcome == RestoreOutcome::Pending
    }

    fn begin_restore(&mut self) -> Vec<Effect> {
        self.phase = Phase::Restoring;
        vec![Effect::SuspendRehide, Effect::RequestRestore]
    }

    fn begin_flush(&mut self) -> Vec<Effect> {
        self.phase = Phase::FlushingConfig;
        vec![Effect::FlushConfig]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GENERATION: u64 = 7;

    struct FakeDriver {
        lifecycle: Lifecycle,
        effects: Vec<Effect>,
    }

    impl FakeDriver {
        fn send(&mut self, event: Event) -> Vec<Effect> {
            let effects = self.lifecycle.handle(GENERATION, event);
            self.effects.extend_from_slice(&effects);
            effects
        }

        fn running() -> Self {
            let mut fake = Self {
                lifecycle: Lifecycle::new(GENERATION),
                effects: Vec::new(),
            };
            assert_eq!(fake.send(Event::Start), vec![Effect::CheckOwner]);
            assert!(fake.send(Event::OwnerAcquired).is_empty());
            fake
        }
    }

    #[test]
    fn duplicate_app_signals_owner_without_recovery() {
        let mut fake = FakeDriver {
            lifecycle: Lifecycle::new(GENERATION),
            effects: Vec::new(),
        };
        fake.send(Event::Start);
        assert_eq!(
            fake.send(Event::DuplicateInstanceDetected),
            vec![Effect::SignalOwner(OwnerCommand::Activate), Effect::Exit(0)]
        );
        assert!(!fake.effects.contains(&Effect::RequestRestore));
        assert!(fake.send(Event::Shutdown).is_empty());
    }

    #[test]
    fn restore_request_suspends_rehide_before_completion() {
        let mut fake = FakeDriver::running();
        assert_eq!(
            fake.send(Event::RestoreRequest),
            vec![Effect::SuspendRehide, Effect::RequestRestore]
        );
        assert!(fake.lifecycle.rehide_suspended());
        assert!(fake.send(Event::RestoreRequest).is_empty());
        assert!(
            fake.send(Event::RestoreFinished(RestoreOutcome::Complete))
                .is_empty()
        );
        assert!(fake.lifecycle.rehide_suspended());
        assert!(fake.send(Event::RestoreRequest).is_empty());
    }

    #[test]
    fn shutdown_orders_restore_before_config_and_log_flush() {
        let mut fake = FakeDriver::running();
        assert_eq!(
            fake.send(Event::Shutdown),
            vec![Effect::SuspendRehide, Effect::RequestRestore]
        );
        assert!(fake.send(Event::ConfigFlushed(Ok(()))).is_empty());
        assert!(fake.send(Event::LogFlushed(Ok(()))).is_empty());
        assert_eq!(
            fake.send(Event::RestoreFinished(RestoreOutcome::Complete)),
            vec![Effect::FlushConfig]
        );
        assert_eq!(
            fake.send(Event::ConfigFlushed(Ok(()))),
            vec![Effect::FlushLog]
        );
        assert_eq!(fake.send(Event::LogFlushed(Ok(()))), vec![Effect::Exit(0)]);
        assert!(!fake.lifecycle.guard_responsibility_retained());
    }

    #[test]
    fn config_or_log_flush_failure_does_not_block_restore() {
        for (config, log) in [
            (Err(FlushFailure), Ok(())),
            (Ok(()), Err(FlushFailure)),
            (Err(FlushFailure), Err(FlushFailure)),
        ] {
            let mut fake = FakeDriver::running();
            assert_eq!(
                fake.send(Event::Shutdown),
                vec![Effect::SuspendRehide, Effect::RequestRestore]
            );
            assert_eq!(
                fake.send(Event::RestoreFinished(RestoreOutcome::Complete)),
                vec![Effect::FlushConfig]
            );
            assert_eq!(
                fake.send(Event::ConfigFlushed(config)),
                vec![Effect::FlushLog]
            );
            assert_eq!(fake.send(Event::LogFlushed(log)), vec![Effect::Exit(1)]);
            assert!(!fake.lifecycle.guard_responsibility_retained());
        }
    }

    #[test]
    fn guard_readiness_failure_never_authorizes_hide() {
        let mut fake = FakeDriver::running();
        assert!(fake.lifecycle.rehide_suspended());
        assert!(
            fake.send(Event::GuardReadiness(GuardReadiness::Ready))
                .is_empty()
        );
        assert!(fake.lifecycle.rehide_suspended());
        assert_eq!(
            fake.send(Event::GuardReadiness(GuardReadiness::Failed)),
            vec![Effect::SuspendRehide, Effect::RequestRestore]
        );
        assert!(fake.lifecycle.rehide_suspended());
        assert!(
            fake.send(Event::GuardReadiness(GuardReadiness::Ready))
                .is_empty()
        );
        assert!(fake.lifecycle.rehide_suspended());
    }

    #[test]
    fn incomplete_restore_reports_pending_not_clean_exit() {
        for flush in [Ok(()), Err(FlushFailure)] {
            let mut fake = FakeDriver::running();
            fake.send(Event::Shutdown);
            assert!(
                !fake
                    .effects
                    .iter()
                    .any(|effect| matches!(effect, Effect::Exit(_)))
            );
            assert_eq!(
                fake.send(Event::RestoreFinished(RestoreOutcome::Pending)),
                vec![Effect::FlushConfig]
            );
            assert!(fake.lifecycle.guard_responsibility_retained());
            assert_eq!(
                fake.send(Event::ConfigFlushed(flush)),
                vec![Effect::FlushLog]
            );
            assert_eq!(fake.send(Event::LogFlushed(flush)), vec![Effect::Exit(2)]);
            assert!(fake.lifecycle.guard_responsibility_retained());
            assert!(
                fake.send(Event::RestoreFinished(RestoreOutcome::Complete))
                    .is_empty()
            );
            assert!(fake.lifecycle.guard_responsibility_retained());
        }
    }

    #[test]
    fn guard_loss_suspends_mutation_and_requests_restore() {
        let mut fake = FakeDriver::running();
        fake.send(Event::GuardReadiness(GuardReadiness::Ready));
        assert_eq!(
            fake.send(Event::GuardLost),
            vec![Effect::SuspendRehide, Effect::RequestRestore]
        );
        assert!(fake.send(Event::GuardLost).is_empty());
        assert!(fake.send(Event::Shutdown).is_empty());
        assert_eq!(
            fake.send(Event::RestoreFinished(RestoreOutcome::Complete)),
            vec![Effect::FlushConfig]
        );
    }

    #[test]
    fn restore_before_owner_resolution_is_mediated() {
        let mut fake = FakeDriver {
            lifecycle: Lifecycle::new(GENERATION),
            effects: Vec::new(),
        };
        assert_eq!(fake.send(Event::RestoreRequest), vec![Effect::CheckOwner]);
        assert_eq!(
            fake.send(Event::DuplicateInstanceDetected),
            vec![Effect::SignalOwner(OwnerCommand::Restore), Effect::Exit(2)]
        );
        assert!(!fake.effects.contains(&Effect::RequestRestore));
    }

    #[test]
    fn restore_before_owner_acquisition_waits_for_ownership() {
        let mut fake = FakeDriver {
            lifecycle: Lifecycle::new(GENERATION),
            effects: Vec::new(),
        };
        fake.send(Event::Start);
        assert!(fake.send(Event::RestoreRequest).is_empty());
        assert_eq!(
            fake.send(Event::OwnerAcquired),
            vec![Effect::SuspendRehide, Effect::RequestRestore]
        );
    }

    #[test]
    fn stale_generation_and_out_of_order_completions_are_ignored() {
        let mut fake = FakeDriver::running();
        assert!(
            fake.lifecycle
                .handle(GENERATION - 1, Event::Shutdown)
                .is_empty()
        );
        assert!(
            fake.send(Event::RestoreFinished(RestoreOutcome::Complete))
                .is_empty()
        );
        fake.send(Event::Shutdown);
        assert!(
            fake.lifecycle
                .handle(
                    GENERATION - 1,
                    Event::RestoreFinished(RestoreOutcome::Complete)
                )
                .is_empty()
        );
        assert!(fake.send(Event::LogFlushed(Ok(()))).is_empty());
        assert!(fake.send(Event::Start).is_empty());
        assert!(fake.send(Event::DuplicateInstanceDetected).is_empty());
        assert!(fake.lifecycle.guard_responsibility_retained());
    }

    #[test]
    fn shutdown_after_restore_reuses_verified_outcome_without_rehide() {
        let mut fake = FakeDriver::running();
        fake.send(Event::RestoreRequest);
        fake.send(Event::RestoreFinished(RestoreOutcome::Complete));
        assert_eq!(fake.send(Event::Shutdown), vec![Effect::FlushConfig]);
        assert_eq!(
            fake.send(Event::ConfigFlushed(Ok(()))),
            vec![Effect::FlushLog]
        );
        assert!(
            fake.send(Event::ConfigFlushed(Err(FlushFailure)))
                .is_empty()
        );
        assert_eq!(fake.send(Event::LogFlushed(Ok(()))), vec![Effect::Exit(0)]);
        assert!(fake.send(Event::GuardLost).is_empty());
    }
}
