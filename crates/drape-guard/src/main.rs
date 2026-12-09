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

    fn launch_args() -> Vec<&'static str> {
        vec![
            "--serve",
            "--owner-pid",
            "1",
            "--owner-created",
            "2",
            "--session",
            "3",
            "--generation",
            "18446744073709551615",
            "--challenge",
            "0123456789aBcDeF0123456789ABCDEF",
        ]
    }

    #[test]
    fn serve_cli_accepts_per_launch_binding() {
        let super::guard_native::Cli::Serve(args) = parse_cli(launch_args()).unwrap();
        assert_eq!(args.generation, u64::MAX);
        assert_eq!(
            args.challenge,
            [
                0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef, 0x01, 0x23, 0x45, 0x67, 0x89, 0xab,
                0xcd, 0xef
            ]
        );
    }

    #[test]
    fn serve_cli_requires_unique_valid_launch_flags() {
        for flag in ["--generation", "--challenge"] {
            let mut missing = launch_args();
            let index = missing.iter().position(|arg| *arg == flag).unwrap();
            missing.drain(index..index + 2);
            assert_eq!(parse_cli(missing), Err(CliError::Refused));
            let mut duplicate = launch_args();
            duplicate.extend([
                flag,
                if flag == "--generation" {
                    "2"
                } else {
                    "00000000000000000000000000000000"
                },
            ]);
            assert_eq!(parse_cli(duplicate), Err(CliError::Refused));
        }
        for generation in ["0", "-1", "18446744073709551616", "abc", ""] {
            let mut args = launch_args();
            args[8] = generation;
            assert_eq!(parse_cli(args), Err(CliError::Refused));
        }
        for challenge in [
            "",
            "0123",
            "000000000000000000000000000000000",
            "g0000000000000000000000000000000",
            "é000000000000000000000000000000",
        ] {
            let mut args = launch_args();
            args[10] = challenge;
            assert_eq!(parse_cli(args), Err(CliError::Refused));
        }
    }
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
