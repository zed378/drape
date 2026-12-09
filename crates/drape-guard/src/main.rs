#![forbid(unsafe_code)]

mod guard_loop;
mod guard_native;
mod guard_server;

fn main() -> std::process::ExitCode {
    if let Ok(guard_native::Cli::Serve(args)) = guard_native::parse_cli(std::env::args().skip(1)) {
        #[cfg(windows)]
        {
            return std::process::ExitCode::from(guard_native::serve(args) as u8);
        }
        #[cfg(not(windows))]
        {
            let _ = args;
        }
    }
    eprintln!(
        "Drape Guard refused startup; no readiness acknowledged and no desktop state changed"
    );
    std::process::ExitCode::from(2)
}

#[cfg(test)]
mod tests {
    use super::guard_native::{CliError, parse_cli};
    #[test]
    fn serve_cli_requires_all_owner_fields() {
        for args in [
            vec!["--serve", "--owner-pid", "1", "--owner-created", "2"],
            vec!["--serve", "--owner-pid", "1", "--session", "3"],
            vec!["--serve", "--owner-created", "2", "--session", "3"],
        ] {
            assert_eq!(parse_cli(args.into_iter()), Err(CliError::Refused));
        }
    }
    #[test]
    fn unknown_or_duplicate_flags_keep_refusal() {
        for args in [
            vec![
                "--serve",
                "--owner-pid",
                "1",
                "--owner-pid",
                "2",
                "--owner-created",
                "3",
                "--session",
                "4",
            ],
            vec![
                "--serve",
                "--owner-pid",
                "1",
                "--owner-created",
                "3",
                "--session",
                "4",
                "--extra",
            ],
            vec![
                "--serve",
                "--owner-pid",
                "0",
                "--owner-created",
                "3",
                "--session",
                "4",
            ],
            vec![
                "--serve",
                "--owner-pid",
                "1",
                "--owner-created",
                "0",
                "--session",
                "4",
            ],
            vec![
                "--serve",
                "--owner-pid",
                "1",
                "--owner-created",
                "3",
                "--session",
                "0",
            ],
        ] {
            assert_eq!(parse_cli(args.into_iter()), Err(CliError::Refused));
        }
    }
}
