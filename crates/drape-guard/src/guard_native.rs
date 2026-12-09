//! Guard process CLI and Windows adapters for R0-05.
#![cfg_attr(not(test), allow(dead_code))] // R0-05 wires this module from the Guard entry point.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ServeArgs {
    pub owner_pid: u32,
    pub owner_created: u64,
    pub session: u32,
    pub generation: u64,
    pub challenge: [u8; 16],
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
    let mut generation = None;
    let mut challenge = None;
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
            "--generation" if generation.is_none() => {
                if !value.bytes().all(|b| b.is_ascii_digit()) || value.is_empty() {
                    return Err(CliError::Refused);
                }
                generation = Some(value.parse::<u64>().map_err(|_| CliError::Refused)?);
                false
            }
            "--challenge" if challenge.is_none() => {
                if value.len() != 32 || !value.bytes().all(|b| b.is_ascii_hexdigit()) {
                    return Err(CliError::Refused);
                }
                let mut bytes = [0; 16];
                for (index, byte) in bytes.iter_mut().enumerate() {
                    *byte = u8::from_str_radix(&value[index * 2..index * 2 + 2], 16)
                        .map_err(|_| CliError::Refused)?;
                }
                challenge = Some(bytes);
                false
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
    let (Some(generation), Some(challenge)) = (generation, challenge) else {
        return Err(CliError::Refused);
    };
    if generation == 0 {
        return Err(CliError::Refused);
    }
    Ok(Cli::Serve(ServeArgs {
        owner_pid,
        owner_created,
        session,
        generation,
        challenge,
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
        guard_pipe::{self, FrameReader, GuardPipeServer, PipeName},
        process_identity::{ProcessHandle, ProcessIdentity, WaitOutcome},
    };
    use std::io;
    use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender};
    use std::time::{Duration, Instant};

    enum ReaderCommand {
        Read,
        Write(Message),
    }
    pub struct PipeTransport {
        frames: Receiver<RecvOutcome>,
        commands: SyncSender<ReaderCommand>,
        writes: Receiver<io::Result<()>>,
        advance_reader: bool,
        epoch: Instant,
        peer_pid: u32,
    }
    impl PipeTransport {
        fn accept(
            create: impl FnOnce() -> io::Result<GuardPipeServer> + Send + 'static,
            epoch: Instant,
        ) -> io::Result<Self> {
            Self::from_reader(
                move || {
                    let connection = create()?.accept()?;
                    let peer = connection.peer_process_id()?;
                    Ok((connection, peer))
                },
                epoch,
            )
        }

        fn from_reader<R: io::Read + io::Write + 'static>(
            open: impl FnOnce() -> io::Result<(R, u32)> + Send + 'static,
            epoch: Instant,
        ) -> io::Result<Self> {
            let (init_tx, init_rx) = mpsc::sync_channel(1);
            // Two decoded frames at most; command/write-result queues each hold one.
            // The connection stays on its creating thread: no raw handle transfer,
            // cloning or unsafe Send implementation is needed. Replies run between
            // reads; dropping commands releases a worker paused after a frame.
            let (frame_tx, frames) = mpsc::sync_channel(2);
            let (commands, command_rx) = mpsc::sync_channel(1);
            let (write_tx, writes) = mpsc::sync_channel(1);
            std::thread::Builder::new()
                .name("guard-pipe-reader".into())
                .spawn(move || {
                    let (mut connection, peer) = match open() {
                        Ok(value) => value,
                        Err(error) => {
                            let _ = init_tx.send(Err(error));
                            return;
                        }
                    };
                    if init_tx.send(Ok(peer)).is_err() {
                        return;
                    }
                    loop {
                        let outcome = match FrameReader::new(&mut connection).read_frame() {
                            Ok(message) => RecvOutcome::Frame(message),
                            Err(error) => read_error(&error),
                        };
                        let terminal = !matches!(outcome, RecvOutcome::Frame(_));
                        if frame_tx.send(outcome).is_err() || terminal {
                            return;
                        }
                        loop {
                            match command_rx.recv() {
                                Ok(ReaderCommand::Read) => break,
                                Ok(ReaderCommand::Write(message)) => {
                                    let result = guard_pipe::write_frame(&mut connection, &message);
                                    let failed = result.is_err();
                                    if write_tx.send(result).is_err() || failed {
                                        return;
                                    }
                                }
                                Err(_) => return,
                            }
                        }
                    }
                })?;
            let peer_pid = init_rx
                .recv()
                .map_err(|_| io::Error::from(io::ErrorKind::BrokenPipe))??;
            Ok(Self {
                frames,
                commands,
                writes,
                advance_reader: false,
                epoch,
                peer_pid,
            })
        }
    }
    fn read_error(error: &io::Error) -> RecvOutcome {
        match error.kind() {
            io::ErrorKind::UnexpectedEof | io::ErrorKind::BrokenPipe => RecvOutcome::Closed,
            _ => RecvOutcome::Invalid,
        }
    }
    impl FrameTransport for PipeTransport {
        fn recv(&mut self, deadline_ms: u64) -> RecvOutcome {
            if self.advance_reader {
                if self.commands.send(ReaderCommand::Read).is_err() {
                    return RecvOutcome::Closed;
                }
                self.advance_reader = false;
            }
            let remaining = deadline_ms.saturating_sub(self.epoch.elapsed().as_millis() as u64);
            match self.frames.recv_timeout(Duration::from_millis(remaining)) {
                Ok(outcome) => {
                    self.advance_reader = matches!(outcome, RecvOutcome::Frame(_));
                    outcome
                }
                Err(RecvTimeoutError::Timeout) => RecvOutcome::Timeout,
                Err(RecvTimeoutError::Disconnected) => RecvOutcome::Closed,
            }
        }
        fn send(&mut self, m: &Message) -> io::Result<()> {
            self.commands
                .send(ReaderCommand::Write(m.clone()))
                .map_err(|_| io::Error::from(io::ErrorKind::BrokenPipe))?;
            self.writes
                .recv()
                .map_err(|_| io::Error::from(io::ErrorKind::BrokenPipe))?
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
        let epoch = Instant::now();
        let Ok(mut t) = PipeTransport::accept(move || GuardPipeServer::create(&n), epoch) else {
            return 2;
        };
        let mut o = Owner::new(id, t.peer_pid);
        let mut r = ShellRestorer;
        let mut c = Clock(epoch);
        let b = Binding {
            generation: a.generation,
            transaction: 1,
            challenge: a.challenge,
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

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::guard_server::{GuardExit, GuardServer};
        use drape_shell_windows::guard_pipe::GuardPipeClient;
        use drape_shell_windows::guard_pipe::GuardPipeConnection;
        use std::sync::{
            Arc,
            atomic::{AtomicU64, AtomicUsize, Ordering},
            mpsc,
        };
        use std::time::Duration;

        const BINDING: Binding = Binding {
            generation: 73,
            transaction: 1,
            challenge: [9; 16],
        };
        static NEXT_PIPE: AtomicU64 = AtomicU64::new(1);

        struct FakeRestore(Arc<AtomicUsize>);
        impl Restorer for FakeRestore {
            fn restore(&mut self) -> RestoreResult {
                self.0.fetch_add(1, Ordering::SeqCst);
                RestoreResult::Complete
            }
        }
        struct Session {
            client: GuardPipeConnection,
            done: mpsc::Receiver<GuardExit>,
            server: std::thread::JoinHandle<()>,
            restores: Arc<AtomicUsize>,
        }
        fn session(mismatch: bool, timeout: u64) -> Session {
            let mut identity = ProcessHandle::current().unwrap().identity().unwrap();
            if mismatch {
                identity.creation_time += 1;
            }
            let name = PipeName::new(
                identity.session_id,
                &format!(
                    "guard-test-{}-{}",
                    std::process::id(),
                    NEXT_PIPE.fetch_add(1, Ordering::Relaxed)
                ),
            )
            .unwrap();
            let server_name = name.clone();
            let (ready_tx, ready_rx) = mpsc::sync_channel(1);
            let (done_tx, done) = mpsc::sync_channel(1);
            let restores = Arc::new(AtomicUsize::new(0));
            let count = restores.clone();
            let server = std::thread::spawn(move || {
                let epoch = Instant::now();
                let mut transport = PipeTransport::accept(
                    move || {
                        let pipe = GuardPipeServer::create(&server_name)?;
                        ready_tx.send(()).unwrap();
                        Ok(pipe)
                    },
                    epoch,
                )
                .unwrap();
                let mut owner = Owner::new(identity, transport.peer_pid);
                let result = GuardServer::new(BINDING, timeout, usize::MAX).run(
                    &mut transport,
                    &mut owner,
                    &mut FakeRestore(count),
                    &mut Clock(epoch),
                );
                done_tx.send(result).unwrap();
            });
            ready_rx.recv_timeout(Duration::from_secs(3)).unwrap();
            Session {
                client: GuardPipeClient::connect(&name).unwrap(),
                done,
                server,
                restores,
            }
        }
        fn arm(client: &mut GuardPipeConnection) {
            guard_pipe::write_frame(
                client,
                &Message::Arm {
                    generation: BINDING.generation,
                    transaction: BINDING.transaction,
                    challenge: BINDING.challenge,
                },
            )
            .unwrap();
        }
        fn ready(client: &mut GuardPipeConnection) {
            assert_eq!(
                FrameReader::new(client).read_frame().unwrap(),
                Message::ReadyAck {
                    generation: BINDING.generation,
                    challenge: BINDING.challenge
                }
            );
        }
        #[test]
        fn in_process_arm_ready_disarm_round_trip() {
            let mut s = session(false, 1500);
            arm(&mut s.client);
            ready(&mut s.client);
            guard_pipe::write_frame(
                &mut s.client,
                &Message::Disarm {
                    generation: BINDING.generation,
                    transaction: BINDING.transaction,
                    sequence: 1,
                },
            )
            .unwrap();
            assert_eq!(
                FrameReader::new(&mut s.client).read_frame().unwrap(),
                Message::DisarmAck {
                    generation: BINDING.generation,
                    transaction: BINDING.transaction,
                    sequence: 1
                }
            );
            assert_eq!(
                s.done.recv_timeout(Duration::from_secs(3)).unwrap(),
                GuardExit::Disarmed
            );
            drop(s.client);
            s.server.join().unwrap();
            assert_eq!(s.restores.load(Ordering::SeqCst), 0);
        }
        #[test]
        fn mismatched_owner_never_gets_ready_ack() {
            let mut s = session(true, 1500);
            // The rejected server may already have disconnected before this write.
            let _ = guard_pipe::write_frame(
                &mut s.client,
                &Message::Arm {
                    generation: BINDING.generation,
                    transaction: BINDING.transaction,
                    challenge: BINDING.challenge,
                },
            );
            assert_eq!(
                s.done.recv_timeout(Duration::from_secs(3)).unwrap(),
                GuardExit::PeerRejected
            );
            assert!(FrameReader::new(&mut s.client).read_frame().is_err());
            drop(s.client);
            s.server.join().unwrap();
            assert_eq!(s.restores.load(Ordering::SeqCst), 0);
        }
        #[test]
        fn silent_owner_times_out_into_restore() {
            let mut s = session(false, 40);
            arm(&mut s.client);
            ready(&mut s.client);
            let result = s.done.recv_timeout(Duration::from_millis(500));
            // Close even on RED so the old blocking reader can finish.
            drop(s.client);
            s.server.join().unwrap();
            assert_eq!(result.unwrap(), GuardExit::RestoredAfterOwnerLoss);
            assert_eq!(s.restores.load(Ordering::SeqCst), 1);
        }

        #[test]
        fn broken_pipe_and_eof_are_closed_but_invalid_data_is_invalid() {
            for kind in [io::ErrorKind::BrokenPipe, io::ErrorKind::UnexpectedEof] {
                assert_eq!(read_error(&io::Error::from(kind)), RecvOutcome::Closed);
            }
            assert_eq!(
                read_error(&io::Error::from(io::ErrorKind::InvalidData)),
                RecvOutcome::Invalid
            );
        }

        #[test]
        fn receive_deadline_expires_with_live_silent_in_memory_reader() {
            struct Silent(mpsc::Receiver<()>);
            impl io::Read for Silent {
                fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                    let _ = self.0.recv();
                    Ok(0)
                }
            }
            impl io::Write for Silent {
                fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
                    Ok(bytes.len())
                }
                fn flush(&mut self) -> io::Result<()> {
                    Ok(())
                }
            }
            let (release, waiting) = mpsc::sync_channel(1);
            let epoch = Instant::now();
            let mut transport =
                PipeTransport::from_reader(move || Ok((Silent(waiting), 1)), epoch).unwrap();
            assert_eq!(transport.recv(20), RecvOutcome::Timeout);
            drop(release);
            assert_eq!(transport.recv(1000), RecvOutcome::Closed);
        }
    }
}
#[cfg(windows)]
pub use windows_adapters::serve;
