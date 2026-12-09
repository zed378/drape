//! Transport-agnostic driver for the authenticated Guard policy.
// R0-05 native wiring will connect process_identity and guard_pipe.
#![cfg_attr(not(test), allow(dead_code))]

use crate::guard_loop::{Binding, Effect, Event, GuardLoop, RestoreResult};
use drape_shell_windows::guard_ipc::Message;
use std::io;

pub trait FrameTransport {
    fn recv(&mut self, deadline_ms: u64) -> RecvOutcome;
    fn send(&mut self, message: &Message) -> io::Result<()>;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RecvOutcome {
    Frame(Message),
    Timeout,
    Closed,
    Invalid,
}

pub trait OwnerWatch {
    fn verify_peer(&mut self) -> PeerCheck;
    fn owner_exited(&mut self, wait_ms: u64) -> bool;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PeerCheck {
    Valid,
    Invalid,
}

pub trait Restorer {
    fn restore(&mut self) -> RestoreResult;
}

pub trait MonotonicClock {
    fn now_ms(&mut self) -> u64;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GuardExit {
    Disarmed,
    RestoredAfterOwnerLoss,
    RestorePending,
    PeerRejected,
    ProtocolError,
}

pub struct GuardServer {
    expected: Binding,
    heartbeat_timeout_ms: u64,
    max_iterations: usize,
}

impl GuardServer {
    pub fn new(expected: Binding, heartbeat_timeout_ms: u64, max_iterations: usize) -> Self {
        Self {
            expected,
            heartbeat_timeout_ms,
            max_iterations,
        }
    }

    pub fn run<T, O, R, C>(
        &self,
        transport: &mut T,
        owner: &mut O,
        restorer: &mut R,
        clock: &mut C,
    ) -> GuardExit
    where
        T: FrameTransport,
        O: OwnerWatch,
        R: Restorer,
        C: MonotonicClock,
    {
        if !matches!(owner.verify_peer(), PeerCheck::Valid) {
            return GuardExit::PeerRejected;
        }
        let mut loop_state = GuardLoop::new(self.heartbeat_timeout_ms);
        let mut armed = false;
        let mut deadline = clock.now_ms().saturating_add(self.heartbeat_timeout_ms);
        for _ in 0..self.max_iterations {
            // Receive owns the deadline wait; a live process must not delay IPC.
            if armed && owner.owner_exited(0) {
                return self.restore_exit(restorer, true);
            }
            let outcome = transport.recv(deadline);
            let (event, protocol_error) = match outcome {
                RecvOutcome::Frame(message) => {
                    if !armed {
                        match message {
                            Message::Arm {
                                generation,
                                transaction,
                                challenge,
                            } if Binding {
                                generation,
                                transaction,
                                challenge,
                            } == self.expected => {}
                            _ => return GuardExit::PeerRejected,
                        }
                    }
                    (Event::Message(message), false)
                }
                RecvOutcome::Timeout => (Event::Tick, false),
                RecvOutcome::Closed => {
                    if armed {
                        return self.restore_exit(restorer, true);
                    }
                    return GuardExit::ProtocolError;
                }
                RecvOutcome::Invalid => {
                    if armed {
                        let _ = restorer.restore();
                    }
                    return GuardExit::ProtocolError;
                }
            };
            if let Some(effect) = loop_state.handle(event, clock.now_ms()) {
                match effect {
                    Effect::ReadyAck {
                        generation,
                        challenge,
                    } => {
                        armed = true;
                        if transport
                            .send(&Message::ReadyAck {
                                generation,
                                challenge,
                            })
                            .is_err()
                        {
                            if armed {
                                let _ = restorer.restore();
                            }
                            return GuardExit::ProtocolError;
                        }
                        deadline = clock.now_ms().saturating_add(self.heartbeat_timeout_ms);
                    }
                    Effect::DisarmAck {
                        generation,
                        transaction,
                        sequence,
                    } => {
                        if transport
                            .send(&Message::DisarmAck {
                                generation,
                                transaction,
                                sequence,
                            })
                            .is_err()
                        {
                            return GuardExit::ProtocolError;
                        }
                        return GuardExit::Disarmed;
                    }
                    Effect::RestoreDesktop { .. } => {
                        let result = restorer.restore();
                        let exit = match result {
                            RestoreResult::Complete => GuardExit::RestoredAfterOwnerLoss,
                            _ => GuardExit::RestorePending,
                        };
                        let _ = loop_state.handle(
                            Event::RestoreResult {
                                generation: self.expected.generation,
                                transaction: self.expected.transaction,
                                result,
                            },
                            clock.now_ms(),
                        );
                        return if protocol_error {
                            GuardExit::ProtocolError
                        } else {
                            exit
                        };
                    }
                }
            }
            if protocol_error {
                return GuardExit::ProtocolError;
            }
            if armed {
                deadline = clock.now_ms().saturating_add(self.heartbeat_timeout_ms);
            }
        }
        if armed {
            let _ = restorer.restore();
        }
        GuardExit::ProtocolError
    }

    fn restore_exit<R: Restorer>(&self, restorer: &mut R, _owner_loss: bool) -> GuardExit {
        match restorer.restore() {
            RestoreResult::Complete => GuardExit::RestoredAfterOwnerLoss,
            _ => GuardExit::RestorePending,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guard_loop::Binding;
    use drape_shell_windows::guard_ipc::Message;
    use std::{cell::Cell, collections::VecDeque, io, rc::Rc};

    const BINDING: Binding = Binding {
        generation: 7,
        transaction: 11,
        challenge: [3; 16],
    };

    fn arm() -> RecvOutcome {
        RecvOutcome::Frame(Message::Arm {
            generation: 7,
            transaction: 11,
            challenge: [3; 16],
        })
    }
    fn disarm() -> RecvOutcome {
        RecvOutcome::Frame(Message::Disarm {
            generation: 7,
            transaction: 11,
            sequence: 1,
        })
    }

    struct Transport {
        frames: VecDeque<RecvOutcome>,
        sent: Vec<Message>,
        deadlines: Vec<u64>,
        now: Rc<Cell<u64>>,
        fail_send: bool,
    }
    impl FrameTransport for Transport {
        fn recv(&mut self, deadline_ms: u64) -> RecvOutcome {
            assert!(
                deadline_ms > self.now.get(),
                "receive must wait for a future deadline"
            );
            self.deadlines.push(deadline_ms);
            let frame = self.frames.pop_front().unwrap_or(RecvOutcome::Closed);
            if matches!(frame, RecvOutcome::Timeout) {
                self.now.set(deadline_ms);
            }
            frame
        }
        fn send(&mut self, message: &Message) -> io::Result<()> {
            if self.fail_send {
                return Err(io::Error::from(io::ErrorKind::BrokenPipe));
            }
            self.sent.push(message.clone());
            Ok(())
        }
    }
    struct Owner {
        valid: bool,
        checks: usize,
        polls: usize,
        exit_at_poll: usize,
    }
    impl OwnerWatch for Owner {
        fn verify_peer(&mut self) -> PeerCheck {
            self.checks += 1;
            if self.valid {
                PeerCheck::Valid
            } else {
                PeerCheck::Invalid
            }
        }
        fn owner_exited(&mut self, wait_ms: u64) -> bool {
            assert!(
                self.checks > 0 && self.valid,
                "never wait on an unvalidated process"
            );
            assert!(wait_ms <= 100);
            self.polls += 1;
            self.polls >= self.exit_at_poll
        }
    }
    struct Restore {
        calls: usize,
        result: RestoreResult,
    }
    impl Restorer for Restore {
        fn restore(&mut self) -> RestoreResult {
            self.calls += 1;
            self.result
        }
    }
    struct Clock(Rc<Cell<u64>>);
    impl MonotonicClock for Clock {
        fn now_ms(&mut self) -> u64 {
            self.0.get()
        }
    }

    struct Harness {
        transport: Transport,
        owner: Owner,
        restore: Restore,
        clock: Clock,
    }
    impl Harness {
        fn new(frames: impl IntoIterator<Item = RecvOutcome>) -> Self {
            let now = Rc::new(Cell::new(10));
            Self {
                transport: Transport {
                    frames: frames.into_iter().collect(),
                    sent: Vec::new(),
                    deadlines: Vec::new(),
                    now: now.clone(),
                    fail_send: false,
                },
                owner: Owner {
                    valid: true,
                    checks: 0,
                    polls: 0,
                    exit_at_poll: usize::MAX,
                },
                restore: Restore {
                    calls: 0,
                    result: RestoreResult::Complete,
                },
                clock: Clock(now),
            }
        }
        fn run(&mut self, max_iterations: usize) -> GuardExit {
            GuardServer::new(BINDING, 100, max_iterations).run(
                &mut self.transport,
                &mut self.owner,
                &mut self.restore,
                &mut self.clock,
            )
        }
        fn no_disarm_ack(&self) {
            assert!(
                !self
                    .transport
                    .sent
                    .iter()
                    .any(|m| matches!(m, Message::DisarmAck { .. }))
            );
        }
    }

    #[test]
    fn invalid_peer_never_receives_ready_ack() {
        let mut h = Harness::new([arm()]);
        h.owner.valid = false;
        assert_eq!(h.run(8), GuardExit::PeerRejected);
        assert!(h.transport.sent.is_empty());
        assert!(h.transport.deadlines.is_empty());
        assert_eq!(h.restore.calls, 0);
        assert_eq!(h.owner.polls, 0);
    }
    #[test]
    fn owner_exit_while_armed_restores() {
        let mut h = Harness::new([arm(), RecvOutcome::Timeout]);
        h.owner.exit_at_poll = 2;
        assert_eq!(h.run(8), GuardExit::RestoredAfterOwnerLoss);
        assert_eq!(h.restore.calls, 1);
        assert_eq!(
            h.transport.sent,
            [Message::ReadyAck {
                generation: 7,
                challenge: [3; 16]
            }]
        );
        h.no_disarm_ack();
    }
    #[test]
    fn pending_restore_exits_without_disarm() {
        let mut h = Harness::new([arm(), RecvOutcome::Timeout, disarm()]);
        h.restore.result = RestoreResult::Pending;
        assert_eq!(h.run(8), GuardExit::RestorePending);
        assert_eq!(h.restore.calls, 1);
        h.no_disarm_ack();
        assert_eq!(h.transport.deadlines, [110, 110]);
    }
    #[test]
    fn disarm_flow_ends_disarmed() {
        let mut h = Harness::new([arm(), disarm()]);
        assert_eq!(h.run(8), GuardExit::Disarmed);
        assert_eq!(h.restore.calls, 0);
        assert_eq!(
            h.transport.sent,
            [
                Message::ReadyAck {
                    generation: 7,
                    challenge: [3; 16]
                },
                Message::DisarmAck {
                    generation: 7,
                    transaction: 11,
                    sequence: 1
                }
            ]
        );
    }
    #[test]
    fn invalid_frame_while_armed_restores_then_reports_protocol_error() {
        for result in [RestoreResult::Complete, RestoreResult::Pending] {
            let mut h = Harness::new([arm(), RecvOutcome::Invalid]);
            h.restore.result = result;
            assert_eq!(h.run(8), GuardExit::ProtocolError);
            assert_eq!(h.restore.calls, 1);
            h.no_disarm_ack();
        }
    }
    #[test]
    fn arm_must_match_expected_generation_transaction_and_challenge() {
        for (generation, transaction, challenge) in
            [(8, 11, [3; 16]), (7, 12, [3; 16]), (7, 11, [4; 16])]
        {
            let mut h = Harness::new([RecvOutcome::Frame(Message::Arm {
                generation,
                transaction,
                challenge,
            })]);
            assert_eq!(h.run(8), GuardExit::PeerRejected);
            assert!(h.transport.sent.is_empty());
            assert_eq!(h.restore.calls, 0);
        }
    }
    #[test]
    fn ready_send_failure_and_iteration_limit_restore_armed_binding() {
        let mut h = Harness::new([arm()]);
        h.transport.fail_send = true;
        assert_eq!(h.run(8), GuardExit::ProtocolError);
        assert_eq!(h.restore.calls, 1);
        let mut h = Harness::new([arm()]);
        assert_eq!(h.run(1), GuardExit::ProtocolError);
        assert_eq!(h.restore.calls, 1);
    }
    #[test]
    fn closed_connection_and_heartbeat_deadline_restore() {
        for outcome in [RecvOutcome::Closed, RecvOutcome::Timeout] {
            let mut h = Harness::new([arm(), outcome]);
            assert_eq!(h.run(8), GuardExit::RestoredAfterOwnerLoss);
            assert_eq!(h.restore.calls, 1);
            h.no_disarm_ack();
        }
    }
}
