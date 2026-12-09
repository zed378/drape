//! Deliberately cannot announce readiness until the R0-05 protocol exists.
#![forbid(unsafe_code)]

mod guard_loop;
mod guard_server;

fn main() -> std::process::ExitCode {
    eprintln!(
        "Drape Guard is unavailable until R0-05; no readiness acknowledged and no desktop state changed"
    );
    std::process::ExitCode::from(2)
}
