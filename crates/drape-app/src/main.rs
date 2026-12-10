//! Foundation composition root. CLI routing precedes UI/renderer initialization.
#![forbid(unsafe_code)]

use std::process::ExitCode;

mod composition;
mod config_runtime;
mod lifecycle;
mod rearm_consent;
mod runtime;
mod tray_commands;
mod window_generation;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Command {
    Run,
    Help,
    Restore,
}

fn parse_command(args: &[std::ffi::OsString]) -> Result<Command, &'static str> {
    match args {
        [] => Ok(Command::Run),
        [arg] if arg == "--help" || arg == "-h" => Ok(Command::Help),
        [arg] if arg == "--restore-desktop" => Ok(Command::Restore),
        _ => Err("unsupported arguments; use --help"),
    }
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match parse_command(&args) {
        Ok(Command::Help) => {
            println!(
                "Drape Rust foundation\nUsage: drape-app [--help | --restore-desktop]\nNative recovery is unavailable until R0-05."
            );
            ExitCode::SUCCESS
        }
        Ok(command @ (Command::Run | Command::Restore)) => {
            let mut effects = AppEffects::default();
            let mut logs = drape_infrastructure::logging::LogQueue::<32>::new();
            ExitCode::from(composition::run(command, &mut effects, &mut logs))
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(2)
        }
    }
}

#[derive(Default)]
struct AppEffects {
    service: Option<drape_core::app_service::DrapeService>,
    #[cfg(windows)]
    instance: Option<drape_shell_windows::single_instance::InstanceMutex>,
}

impl composition::Effects for AppEffects {
    fn load_config(&mut self) -> config_runtime::LoadOutcome {
        #[cfg(windows)]
        let loaded = config_runtime::open_store()
            .map(|store| config_runtime::load_service(store, drape_core::ports::OperationId(1)));
        #[cfg(not(windows))]
        let loaded: Result<_, config_runtime::LoadOutcome> =
            Err(config_runtime::LoadOutcome::Degraded);

        let (service, outcome) =
            loaded.unwrap_or_else(|outcome| (config_runtime::degraded_service(), outcome));
        // TODO R1-05: connect commands and save/flush to the retained service and store.
        self.service = Some(service);
        outcome
    }

    fn acquire_owner(&mut self) -> Result<bool, ()> {
        #[cfg(windows)]
        {
            use drape_shell_windows::single_instance::{
                InstanceMutex, InstanceName, InstanceOutcome, current_session_id,
            };
            let session_id = current_session_id().map_err(|error| {
                eprintln!("Could not determine the Windows session: {error}");
            })?;
            let name = InstanceName::new(session_id, "Drape").map_err(|_| ())?;
            match InstanceMutex::create(&name) {
                InstanceOutcome::Acquired(owner) => {
                    self.instance = Some(owner);
                    Ok(true)
                }
                InstanceOutcome::AlreadyOwned(owner) => {
                    self.instance = Some(owner);
                    Ok(false)
                }
                InstanceOutcome::Failed(error) => {
                    eprintln!("Could not reserve the Drape session: {error}");
                    Err(())
                }
            }
        }
        #[cfg(not(windows))]
        {
            Err(())
        }
    }

    fn duplicate_notice(&mut self) {
        eprintln!("A Drape instance already owns this session; no signalling is available.");
    }

    fn run_ui(&mut self) -> Result<(), ()> {
        runtime::run_ui().map_err(|_| {
            eprintln!("Drape UI could not start");
        })
    }

    fn suspend_rehide(&mut self) {}

    fn restore_desktop(&mut self) -> Result<(), ()> {
        drape_shell_windows::recovery::restore_desktop().map_err(|error| {
            eprintln!("{error}");
        })
    }

    fn native_icon_visibility(&self) -> bool {
        drape_shell_windows::capabilities().native_icon_visibility
    }

    fn flush_config(&mut self) -> Result<(), lifecycle::FlushFailure> {
        Ok(())
    }

    fn flush_log<const N: usize>(
        &mut self,
        logs: &mut drape_infrastructure::logging::LogQueue<N>,
    ) -> Result<(), lifecycle::FlushFailure> {
        let Ok(store) = runtime::DirectoryStore::open() else {
            eprintln!("Drape log store unavailable; retaining only the bounded queue");
            return Err(lifecycle::FlushFailure);
        };
        let mut sink = Some(drape_infrastructure::logging_sink::LogSink::new(store));
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_secs())
            .unwrap_or(0);
        let report = runtime::flush_queue(&mut sink, logs, now);
        if report.failed > 0 {
            eprintln!("Drape log flush reported {} failure(s)", report.failed);
        }
        Ok(())
    }

    fn log_overflow(&mut self) {
        eprintln!("A lifecycle log event was dropped because the bounded queue is full.");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Command, &'static str> {
        parse_command(
            &args
                .iter()
                .map(std::ffi::OsString::from)
                .collect::<Vec<_>>(),
        )
    }

    #[test]
    fn restore_is_selected_before_ui_startup() {
        assert_eq!(parse(&["--restore-desktop"]), Ok(Command::Restore));
    }

    #[test]
    fn help_and_default_route_are_explicit() {
        assert_eq!(parse(&["--help"]), Ok(Command::Help));
        assert_eq!(parse(&["-h"]), Ok(Command::Help));
        assert_eq!(parse(&[]), Ok(Command::Run));
    }

    #[test]
    fn unknown_and_combined_arguments_fail_closed() {
        assert!(parse(&["--unknown"]).is_err());
        assert!(parse(&["--restore-desktop", "--help"]).is_err());
    }
}
