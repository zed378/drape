//! Runtime adapters for tray commands and the bounded application log.
#![cfg_attr(not(test), allow(dead_code))] // R0-09 wiring is consumed by the composition root.

use crate::tray_commands::{Admission, AppCommand, TrayCommandRouter};
use drape_infrastructure::logging::{LogDate, LogQueue};
use drape_infrastructure::logging_sink::{AppendOutcome, LogFileStore, LogSink, SinkReport};

pub(crate) fn run_ui() -> Result<(), ()> {
    let accessibility = {
        #[cfg(windows)]
        {
            use drape_shell_windows::accessibility_settings::{
                WindowsHighContrastReader, read_accessibility_preferences,
            };
            read_accessibility_preferences(&WindowsHighContrastReader).unwrap_or_default()
        }
        #[cfg(not(windows))]
        {
            drape_core::AccessibilityPreferences::default()
        }
    };
    // Owned by this frame so the tray outlives `on_started` and is dropped after the
    // UI loop returns, before shutdown restore and flushes run in the caller.
    #[cfg(windows)]
    let tray_runtime: std::rc::Rc<std::cell::RefCell<Option<native::TrayRuntime>>> =
        std::rc::Rc::default();
    let result = drape_ui::run_with_started(drape_ui::RunOptions { accessibility }, |ui| {
        #[cfg(windows)]
        native::start(&tray_runtime, ui);
        #[cfg(not(windows))]
        let _ = ui;
    })
    .map_err(|_| ());
    #[cfg(windows)]
    native::stop(&tray_runtime);
    result
}

#[cfg(windows)]
mod native {
    use super::{CommandEffects, CommandRuntime, optional_tray, tray_menu};
    use crate::tray_commands::AppCommand;
    use drape_shell_windows::tray::{TrayEvent, TrayIconSpec, WindowsTray};
    use std::{
        cell::RefCell,
        rc::{Rc, Weak},
    };

    const TRAY_GENERATION: u64 = 1;

    pub(super) struct TrayRuntime {
        tray: WindowsTray,
        commands: CommandRuntime,
        next_delivery: u64,
    }

    struct UiEffects<'a> {
        ui: &'a drape_ui::UiHandle,
    }

    impl CommandEffects for UiEffects<'_> {
        fn quit(&mut self) {
            self.ui.quit();
        }
        fn restore(&mut self) -> bool {
            drape_shell_windows::recovery::restore_desktop().is_ok()
        }
        fn record(&mut self, command: AppCommand, succeeded: bool) {
            // TODO(R1-05): route into the redacted lifecycle queue once it is shared.
            if !succeeded {
                eprintln!("Drape tray command {command:?} was not completed");
            }
        }
        fn flush(&mut self) {}
    }

    pub(super) fn start(slot: &Rc<RefCell<Option<TrayRuntime>>>, ui: drape_ui::UiHandle) {
        let Ok(spec) = TrayIconSpec::new("Drape") else {
            return;
        };
        let weak = Rc::downgrade(slot);
        let waker_ui = ui.clone();
        let waker = Box::new(move || {
            let weak = weak.clone();
            let ui = waker_ui.clone();
            waker_ui.defer(move || drain(&weak, &ui));
        });
        let created = WindowsTray::create_with_menu(spec, TRAY_GENERATION, tray_menu(), waker);
        if let Some(tray) = optional_tray(created, || {
            eprintln!("Drape tray could not start; continuing without tray");
        }) {
            *slot.borrow_mut() = Some(TrayRuntime {
                tray,
                commands: CommandRuntime::new(),
                next_delivery: 1,
            });
        }
    }

    fn drain(slot: &Weak<RefCell<Option<TrayRuntime>>>, ui: &drape_ui::UiHandle) {
        let Some(slot) = slot.upgrade() else {
            return;
        };
        let Ok(mut guard) = slot.try_borrow_mut() else {
            return;
        };
        let Some(runtime) = guard.as_mut() else {
            return;
        };
        while let Some(event) = runtime.tray.try_recv() {
            let Ok(event) = runtime.tray.handle(TRAY_GENERATION, event) else {
                continue;
            };
            if let TrayEvent::Command(raw_id) = event {
                let delivery = runtime.next_delivery;
                runtime.next_delivery = runtime.next_delivery.saturating_add(1);
                let mut effects = UiEffects { ui };
                runtime.commands.dispatch(
                    TRAY_GENERATION,
                    delivery,
                    u32::from(raw_id),
                    &mut effects,
                );
            }
        }
    }

    pub(super) fn stop(slot: &Rc<RefCell<Option<TrayRuntime>>>) {
        if let Some(mut runtime) = slot.borrow_mut().take() {
            let _ = runtime.tray.shutdown();
        }
    }
}

pub(crate) fn tray_menu() -> drape_shell_windows::tray::TrayMenu {
    use drape_shell_windows::tray::{TrayLabel, TrayMenu, TrayMenuItem};
    TrayMenu::new(
        [
            (1, "Settings", true),
            (2, "Restore desktop icons", true),
            (4, "Re-enable icon hiding", false),
            (3, "Quit", true),
        ]
        .into_iter()
        .map(|(raw_id, label, enabled)| TrayMenuItem {
            raw_id,
            label: TrayLabel::new(label).expect("static tray labels are valid"),
            enabled,
        }),
    )
    .expect("static tray menu has unique IDs")
}

pub(crate) fn optional_tray<T, E>(result: Result<T, E>, on_failure: impl FnOnce()) -> Option<T> {
    result.map_or_else(
        |_| {
            on_failure();
            None
        },
        Some,
    )
}

pub(crate) trait CommandEffects {
    fn quit(&mut self);
    fn restore(&mut self) -> bool;
    fn record(&mut self, command: AppCommand, succeeded: bool);
    fn flush(&mut self);
}

pub(crate) struct CommandRuntime {
    router: TrayCommandRouter<16, 64>,
}

const QUIT_RAW_ID: u32 = 3;
impl CommandRuntime {
    pub(crate) fn new() -> Self {
        Self {
            router: TrayCommandRouter::new(1),
        }
    }
    fn quit_requested(&self, command_id: u32) -> bool {
        command_id == QUIT_RAW_ID
    }

    pub(crate) fn dispatch<E: CommandEffects>(
        &mut self,
        generation: u64,
        delivery_id: u64,
        command_id: u32,
        effects: &mut E,
    ) {
        if self.router.enqueue(generation, delivery_id, command_id) != Admission::Queued {
            return;
        }
        self.router
            .drain_on_app_event_loop(|command| match command {
                AppCommand::OpenSettings => effects.record(command, true),
                AppCommand::RestoreDesktopIcons => {
                    let restored = effects.restore();
                    effects.record(command, restored);
                }
                AppCommand::RequestRearm => effects.record(command, false),
                AppCommand::Quit => {
                    effects.quit();
                    effects.flush();
                }
            });
        if self.quit_requested(command_id) {
            self.router.shutdown();
        }
    }
}

pub(crate) fn flush_queue<S: LogFileStore, const N: usize>(
    sink: &mut Option<LogSink<S>>,
    queue: &mut LogQueue<N>,
    seconds: u64,
) -> SinkReport {
    let Some(sink) = sink.as_mut() else {
        return drop_report(queue);
    };
    let Some(date) = utc_date(seconds) else {
        return drop_report(queue);
    };
    sink.drain(queue, date, seconds.saturating_mul(1_000))
}
fn drop_report<const N: usize>(queue: &mut LogQueue<N>) -> SinkReport {
    let mut report = SinkReport {
        failed: 1,
        ..SinkReport::default()
    };
    while queue.pop().is_some() {
        report.dropped += 1;
    }
    report
}

pub(crate) fn utc_date(seconds: u64) -> Option<LogDate> {
    let days = seconds / 86_400;
    let z = i64::try_from(days).ok()?.checked_add(719_468)?;
    let era = (if z >= 0 { z } else { z - 146_096 }) / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    let year = y + i64::from(month <= 2);
    LogDate::new(
        u16::try_from(year).ok()?,
        u8::try_from(month).ok()?,
        u8::try_from(day).ok()?,
    )
}

pub(crate) struct DirectoryStore {
    directory: drape_shell_windows::log_directory::LogDirectory,
}
impl DirectoryStore {
    pub(crate) fn open() -> std::io::Result<Self> {
        Ok(Self {
            directory: drape_shell_windows::log_directory::LogDirectory::open_default()?,
        })
    }
}
impl LogFileStore for DirectoryStore {
    type Error = std::io::Error;
    fn append(
        &mut self,
        name: &str,
        bytes: &[u8],
        limit: usize,
    ) -> Result<AppendOutcome, Self::Error> {
        if bytes.len() > limit {
            return Ok(AppendOutcome::Full);
        }
        self.directory
            .append(name, bytes)
            .map(|()| AppendOutcome::Written)
    }
    fn list_names(&mut self) -> Result<Vec<String>, Self::Error> {
        self.directory.list()
    }
    fn delete(&mut self, name: &str) -> Result<(), Self::Error> {
        self.directory.delete(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tray_commands::AppCommand;
    use drape_infrastructure::logging::{EventCode, LogOutcome, RedactedLogEvent};

    #[derive(Default)]
    struct FakeCommands {
        quits: usize,
        flushes: usize,
        outcomes: Vec<(AppCommand, bool)>,
    }
    impl CommandEffects for FakeCommands {
        fn quit(&mut self) {
            self.quits += 1;
        }
        fn restore(&mut self) -> bool {
            false
        }
        fn record(&mut self, command: AppCommand, succeeded: bool) {
            self.outcomes.push((command, succeeded));
        }
        fn flush(&mut self) {
            self.flushes += 1;
        }
    }
    #[test]
    fn tray_menu_has_rearm_disabled_while_hiding_is_disabled() {
        let menu = tray_menu();
        let items: Vec<_> = menu
            .items()
            .iter()
            .map(|i| (i.raw_id, i.label.as_str(), i.enabled))
            .collect();
        assert_eq!(
            items,
            [
                (1, "Settings", true),
                (2, "Restore desktop icons", true),
                (4, "Re-enable icon hiding", false),
                (3, "Quit", true)
            ]
        );
    }
    #[test]
    fn tray_quit_command_requests_ui_quit_once() {
        let mut runtime = CommandRuntime::new();
        let mut effects = FakeCommands::default();
        runtime.dispatch(1, 1, 4, &mut effects);
        runtime.dispatch(1, 2, 3, &mut effects);
        runtime.dispatch(1, 2, 3, &mut effects);
        runtime.dispatch(1, 3, 3, &mut effects);
        assert_eq!(effects.quits, 1);
        assert_eq!(effects.flushes, 1);
        assert_eq!(effects.outcomes, [(AppCommand::RequestRearm, false)]);
    }
    #[test]
    fn tray_creation_failure_keeps_app_running() {
        let mut failures = 0;
        assert!(optional_tray(Err::<(), _>(()), || failures += 1).is_none());
        assert_eq!(failures, 1);
        assert_eq!(optional_tray(Ok::<_, ()>(42), || panic!()), Some(42));
    }
    #[derive(Default)]
    struct FakeStore {
        lines: Vec<Vec<u8>>,
        fail: bool,
    }
    impl LogFileStore for FakeStore {
        type Error = ();
        fn append(&mut self, _: &str, bytes: &[u8], _: usize) -> Result<AppendOutcome, ()> {
            if self.fail {
                return Err(());
            }
            self.lines.push(bytes.to_vec());
            Ok(AppendOutcome::Written)
        }
        fn list_names(&mut self) -> Result<Vec<String>, ()> {
            Ok(Vec::new())
        }
        fn delete(&mut self, _: &str) -> Result<(), ()> {
            Ok(())
        }
    }
    #[test]
    fn flush_log_drains_queue_into_store_and_reports_failures() {
        for fail in [false, true] {
            let mut sink = Some(LogSink::new(FakeStore {
                fail,
                ..Default::default()
            }));
            let mut queue = LogQueue::<2>::new();
            queue
                .push(
                    RedactedLogEvent::new(EventCode::Startup, LogOutcome::Succeeded, &[]).unwrap(),
                )
                .unwrap();
            let report = flush_queue(&mut sink, &mut queue, 0);
            assert!(queue.pop().is_none());
            assert_eq!(report.written, usize::from(!fail));
            assert_eq!(report.failed, usize::from(fail));
            assert_eq!(sink.unwrap().into_store().lines.len(), usize::from(!fail));
        }
        let mut queue = LogQueue::<2>::new();
        queue
            .push(RedactedLogEvent::new(EventCode::Logging, LogOutcome::Pending, &[]).unwrap())
            .unwrap();
        let report = flush_queue::<FakeStore, 2>(&mut None, &mut queue, 0);
        assert_eq!(report.failed, 1);
        assert_eq!(report.dropped, 1);
    }
    #[test]
    fn utc_date_conversion_handles_epoch_leap_day_and_far_future() {
        for (seconds, expected) in [
            (0, (1970, 1, 1)),
            (951_782_400, (2000, 2, 29)),
            (4_102_444_800, (2100, 1, 1)),
            (253_402_300_799, (9999, 12, 31)),
        ] {
            assert_eq!(
                utc_date(seconds),
                LogDate::new(expected.0, expected.1, expected.2)
            );
        }
        assert_eq!(utc_date(253_402_300_800), None);
        assert_eq!(utc_date(u64::MAX), None);
    }
}
