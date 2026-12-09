//! Guard process CLI and Windows adapters for R0-05.
#![cfg_attr(not(test), allow(dead_code))] // R0-05 wires this module from the Guard entry point.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ServeArgs {
    pub owner_pid: u32,
    pub owner_created: u64,
    pub session: u32,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CliError {
    Refused,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Cli {
    Serve(ServeArgs),
}

pub fn parse_cli<I, S>(args: I) -> Result<Cli, CliError>
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    let mut it = args.into_iter().map(Into::into);
    if it.next().as_deref() != Some("--serve") {
        return Err(CliError::Refused);
    }
    let mut pid = None;
    let mut created = None;
    let mut session = None;
    while let Some(flag) = it.next() {
        let value = it.next().ok_or(CliError::Refused)?;
        if value.starts_with('-') {
            return Err(CliError::Refused);
        }
        let bad = match flag.as_str() {
            "--owner-pid" => {
                if pid.is_some() {
                    true
                } else {
                    pid = Some(value.parse().map_err(|_| CliError::Refused)?);
                    false
                }
            }
            "--owner-created" => {
                if created.is_some() {
                    true
                } else {
                    created = Some(value.parse().map_err(|_| CliError::Refused)?);
                    false
                }
            }
            "--session" => {
                if session.is_some() {
                    true
                } else {
                    session = Some(value.parse().map_err(|_| CliError::Refused)?);
                    false
                }
            }
            _ => true,
        };
        if bad {
            return Err(CliError::Refused);
        }
    }
    let (Some(owner_pid), Some(owner_created), Some(session)) = (pid, created, session) else {
        return Err(CliError::Refused);
    };
    if owner_pid == 0 || owner_created == 0 || session == 0 {
        return Err(CliError::Refused);
    }
    Ok(Cli::Serve(ServeArgs {
        owner_pid,
        owner_created,
        session,
    }))
}

#[cfg(windows)]
mod windows_adapters {
    use super::*;
    use crate::guard_loop::{Binding, RestoreResult};
    use crate::guard_server::{
        FrameTransport, MonotonicClock, OwnerWatch, PeerCheck, RecvOutcome, Restorer,
    };
    use drape_shell_windows::{
        guard_ipc::Message,
        guard_pipe::{self, FrameReader, GuardPipeConnection, GuardPipeServer, PipeName},
        process_identity::{ProcessHandle, ProcessIdentity, WaitOutcome},
    };
    use std::io;
    use std::time::Instant;
    pub struct PipeTransport {
        connection: GuardPipeConnection,
        peer_pid: u32,
    }
    impl PipeTransport {
        fn accept(s: GuardPipeServer) -> io::Result<Self> {
            let c = s.accept()?;
            let p = c.peer_process_id()?;
            Ok(Self {
                connection: c,
                peer_pid: p,
            })
        }
    }
    impl FrameTransport for PipeTransport {
        fn recv(&mut self, _: u64) -> RecvOutcome {
            match FrameReader::new(&mut self.connection).read_frame() {
                Ok(m) => RecvOutcome::Frame(m),
                Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => RecvOutcome::Closed,
                Err(_) => RecvOutcome::Invalid,
            }
        }
        fn send(&mut self, m: &Message) -> io::Result<()> {
            guard_pipe::write_frame(&mut self.connection, m)
        }
    }
    struct Owner {
        expected: ProcessIdentity,
        peer: u32,
        handle: Option<ProcessHandle>,
    }
    impl Owner {
        fn new(e: ProcessIdentity, p: u32) -> Self {
            Self {
                expected: e,
                peer: p,
                handle: None,
            }
        }
    }
    impl OwnerWatch for Owner {
        fn verify_peer(&mut self) -> PeerCheck {
            let Ok(h) = ProcessHandle::open_validated(&self.expected) else {
                return PeerCheck::Invalid;
            };
            let Ok(i) = h.identity() else {
                return PeerCheck::Invalid;
            };
            if i.pid != self.peer || !i.matches(&self.expected) {
                return PeerCheck::Invalid;
            }
            match h.same_user_as_current() {
                Ok(true) => {
                    self.handle = Some(h);
                    PeerCheck::Valid
                }
                _ => PeerCheck::Invalid,
            }
        }
        fn owner_exited(&mut self, ms: u64) -> bool {
            let Some(h) = self.handle.as_ref() else {
                return true;
            };
            matches!(
                h.wait(ms.min(u64::from(u32::MAX - 1)) as u32),
                Ok(WaitOutcome::Exited) | Err(_)
            )
        }
    }
    struct ShellRestorer;
    impl Restorer for ShellRestorer {
        fn restore(&mut self) -> RestoreResult {
            match drape_shell_windows::recovery::restore_desktop() {
                Ok(()) => RestoreResult::Complete,
                Err(_) => RestoreResult::Pending,
            }
        }
    }
    struct Clock(Instant);
    impl MonotonicClock for Clock {
        fn now_ms(&mut self) -> u64 {
            self.0.elapsed().as_millis() as u64
        }
    }
    pub fn serve(a: ServeArgs) -> i32 {
        let Some(id) = ProcessIdentity::new(a.owner_pid, a.session, a.owner_created) else {
            return 2;
        };
        let Ok(n) = PipeName::new(a.session, "Drape") else {
            return 2;
        };
        let Ok(s) = GuardPipeServer::create(&n) else {
            return 2;
        };
        let Ok(mut t) = PipeTransport::accept(s) else {
            return 2;
        };
        let mut o = Owner::new(id, t.peer_pid);
        let mut r = ShellRestorer;
        let mut c = Clock(Instant::now());
        let b = Binding {
            generation: 1,
            transaction: 1,
            challenge: [0; 16],
        };
        match crate::guard_server::GuardServer::new(b, 5000, usize::MAX)
            .run(&mut t, &mut o, &mut r, &mut c)
        {
            crate::guard_server::GuardExit::Disarmed
            | crate::guard_server::GuardExit::RestoredAfterOwnerLoss => 0,
            crate::guard_server::GuardExit::RestorePending => 1,
            _ => 2,
        }
    }
}
#[cfg(windows)]
pub use windows_adapters::serve;
