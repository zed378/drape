//! Transport-free Guard policy; effects do not grant native mutation authority.
// R0-05 transport wiring will connect this module after authenticated IPC exists.
#![cfg_attr(not(test), allow(dead_code))]

use drape_shell_windows::guard_ipc::{Message, ReplayWindow};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Binding {
    pub generation: u64,
    pub transaction: u64,
    pub challenge: [u8; 16],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum State {
    Idle,
    Armed {
        binding: Binding,
        last_heartbeat_ms: u64,
    },
    RestorePending {
        binding: Binding,
        in_flight: bool,
    },
    Restored {
        binding: Binding,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RestoreResult {
    /// Caller verified restoration and committed the durable Safe state.
    Complete,
    Pending,
    Unavailable,
}

/// Local events and messages must come from the authenticated bound transport.
#[derive(Clone, Debug)]
pub enum Event {
    Message(Message),
    Tick,
    OwnerLost {
        generation: u64,
        transaction: u64,
    },
    RestoreResult {
        generation: u64,
        transaction: u64,
        result: RestoreResult,
    },
    /// Caller has reconciled earlier work and authorized another bounded attempt.
    RetryRestore {
        generation: u64,
        transaction: u64,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Effect {
    ReadyAck {
        generation: u64,
        challenge: [u8; 16],
    },
    RestoreDesktop {
        generation: u64,
        transaction: u64,
    },
    DisarmAck {
        generation: u64,
        transaction: u64,
        sequence: u64,
    },
}

/// Owns one binding at a time, retaining replay protection after disarm.
pub struct GuardLoop {
    state: State,
    replay: ReplayWindow,
    timeout_ms: u64,
    now_ms: u64,
}

impl GuardLoop {
    pub fn new(timeout_ms: u64) -> Self {
        Self {
            state: State::Idle,
            replay: ReplayWindow::default(),
            timeout_ms,
            now_ms: 0,
        }
    }

    pub fn state(&self) -> State {
        self.state
    }

    /// The caller supplies monotonic elapsed milliseconds and drives deadline ticks.
    /// At most one effect is returned; no event or effect queue is retained.
    pub fn handle(&mut self, event: Event, now_ms: u64) -> Option<Effect> {
        self.now_ms = self.now_ms.max(now_ms);
        if let State::Armed {
            binding,
            last_heartbeat_ms,
        } = self.state
        {
            // A late heartbeat or disarm cannot cancel an already expired deadline.
            if self.now_ms.saturating_sub(last_heartbeat_ms) >= self.timeout_ms {
                return Some(self.request_restore(binding));
            }
        }

        match event {
            Event::Message(Message::Arm {
                generation,
                transaction,
                challenge,
            }) => {
                if self.state != State::Idle || self.replay.accept(generation, 0).is_err() {
                    return None;
                }
                self.state = State::Armed {
                    binding: Binding {
                        generation,
                        transaction,
                        challenge,
                    },
                    last_heartbeat_ms: self.now_ms,
                };
                Some(Effect::ReadyAck {
                    generation,
                    challenge,
                })
            }
            Event::Message(Message::Heartbeat {
                generation,
                sequence,
            }) => {
                let State::Armed { binding, .. } = self.state else {
                    return None;
                };
                if generation == binding.generation
                    && self.replay.accept(generation, sequence).is_ok()
                {
                    self.state = State::Armed {
                        binding,
                        last_heartbeat_ms: self.now_ms,
                    };
                }
                None
            }
            Event::Message(Message::Disarm {
                generation,
                transaction,
                sequence,
            }) => {
                let binding = self.binding()?;
                // Validate the transaction before consuming its sequence number.
                if generation != binding.generation
                    || transaction != binding.transaction
                    || self.replay.accept(generation, sequence).is_err()
                {
                    return None;
                }
                if matches!(self.state, State::RestorePending { .. }) {
                    return None;
                }
                self.state = State::Idle;
                Some(Effect::DisarmAck {
                    generation,
                    transaction,
                    sequence,
                })
            }
            Event::Message(Message::RestoreNow {
                generation,
                sequence,
            }) => {
                let State::Armed { binding, .. } = self.state else {
                    return None;
                };
                if generation != binding.generation
                    || self.replay.accept(generation, sequence).is_err()
                {
                    return None;
                }
                Some(self.request_restore(binding))
            }
            Event::OwnerLost {
                generation,
                transaction,
            } => {
                let State::Armed { binding, .. } = self.state else {
                    return None;
                };
                if generation != binding.generation || transaction != binding.transaction {
                    return None;
                }
                Some(self.request_restore(binding))
            }
            Event::RestoreResult {
                generation,
                transaction,
                result,
            } => {
                let State::RestorePending {
                    binding,
                    in_flight: true,
                } = self.state
                else {
                    return None;
                };
                if generation == binding.generation && transaction == binding.transaction {
                    self.state = match result {
                        RestoreResult::Complete => State::Restored { binding },
                        RestoreResult::Pending | RestoreResult::Unavailable => {
                            State::RestorePending {
                                binding,
                                in_flight: false,
                            }
                        }
                    };
                }
                None
            }
            Event::RetryRestore {
                generation,
                transaction,
            } => {
                let State::RestorePending {
                    binding,
                    in_flight: false,
                } = self.state
                else {
                    return None;
                };
                if generation != binding.generation || transaction != binding.transaction {
                    return None;
                }
                Some(self.request_restore(binding))
            }
            Event::Tick | Event::Message(Message::ReadyAck { .. } | Message::DisarmAck { .. }) => {
                None
            }
        }
    }

    fn binding(&self) -> Option<Binding> {
        match self.state {
            State::Idle => None,
            State::Armed { binding, .. }
            | State::RestorePending { binding, .. }
            | State::Restored { binding } => Some(binding),
        }
    }

    fn request_restore(&mut self, binding: Binding) -> Effect {
        self.state = State::RestorePending {
            binding,
            in_flight: true,
        };
        Effect::RestoreDesktop {
            generation: binding.generation,
            transaction: binding.transaction,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BINDING: Binding = Binding {
        generation: 7,
        transaction: 11,
        challenge: [3; 16],
    };

    fn arm() -> Event {
        Event::Message(Message::Arm {
            generation: BINDING.generation,
            transaction: BINDING.transaction,
            challenge: BINDING.challenge,
        })
    }

    fn heartbeat(generation: u64, sequence: u64) -> Event {
        Event::Message(Message::Heartbeat {
            generation,
            sequence,
        })
    }

    fn disarm(transaction: u64, sequence: u64) -> Event {
        Event::Message(Message::Disarm {
            generation: BINDING.generation,
            transaction,
            sequence,
        })
    }

    fn restore_effect() -> Option<Effect> {
        Some(Effect::RestoreDesktop {
            generation: BINDING.generation,
            transaction: BINDING.transaction,
        })
    }

    fn reply(result: RestoreResult) -> Event {
        Event::RestoreResult {
            generation: BINDING.generation,
            transaction: BINDING.transaction,
            result,
        }
    }

    #[test]
    fn arm_then_ready_ack_once() {
        let mut guard = GuardLoop::new(100);
        assert_eq!(guard.state(), State::Idle);
        assert_eq!(
            guard.handle(arm(), 10),
            Some(Effect::ReadyAck {
                generation: BINDING.generation,
                challenge: BINDING.challenge,
            })
        );
        assert!(matches!(
            guard.state(),
            State::Armed {
                binding: BINDING,
                ..
            }
        ));
        assert_eq!(guard.handle(arm(), 20), None);
        assert_eq!(guard.handle(Event::Tick, 110), restore_effect());
    }

    #[test]
    fn heartbeat_timeout_requests_restore() {
        let mut guard = GuardLoop::new(100);
        guard.handle(arm(), 10);
        assert_eq!(guard.handle(heartbeat(7, 1), 90), None);
        assert_eq!(guard.handle(Event::Tick, 189), None);
        assert_eq!(guard.handle(Event::Tick, 190), restore_effect());
        assert_eq!(guard.handle(Event::Tick, 191), None);
        assert!(matches!(guard.state(), State::RestorePending { .. }));
    }

    #[test]
    fn owner_loss_requests_restore_immediately() {
        let mut guard = GuardLoop::new(100);
        guard.handle(arm(), 10);
        let loss = Event::OwnerLost {
            generation: 7,
            transaction: 11,
        };
        assert_eq!(guard.handle(loss.clone(), 11), restore_effect());
        assert_eq!(guard.handle(loss, 12), None);
    }

    #[test]
    fn pending_restore_never_disarms() {
        for result in [RestoreResult::Pending, RestoreResult::Unavailable] {
            let mut guard = GuardLoop::new(100);
            guard.handle(arm(), 10);
            assert_eq!(guard.handle(Event::Tick, 110), restore_effect());
            assert_eq!(guard.handle(disarm(11, 1), 111), None);
            assert_eq!(guard.handle(reply(result), 112), None);
            assert_eq!(guard.handle(disarm(11, 2), 113), None);
            assert_eq!(guard.handle(heartbeat(7, 3), 114), None);
            assert_eq!(guard.handle(arm(), 115), None);
            assert!(matches!(guard.state(), State::RestorePending { .. }));
            let retry = Event::RetryRestore {
                generation: 7,
                transaction: 11,
            };
            assert_eq!(guard.handle(retry.clone(), 116), restore_effect());
            assert_eq!(guard.handle(retry, 117), None);
        }
    }

    #[test]
    fn stale_generation_and_replayed_messages_are_ignored() {
        let mut guard = GuardLoop::new(100);
        guard.handle(arm(), 10);
        assert_eq!(guard.handle(heartbeat(7, 1), 20), None);
        for generation in [6, 8] {
            assert_eq!(guard.handle(heartbeat(generation, 500), 90), None);
        }
        assert_eq!(guard.handle(disarm(12, 500), 91), None);
        assert_eq!(guard.handle(heartbeat(7, 1), 92), None);
        assert_eq!(guard.handle(heartbeat(7, 0), 93), None);
        assert_eq!(
            guard.handle(
                Event::OwnerLost {
                    generation: 7,
                    transaction: 12
                },
                94
            ),
            None
        );
        assert_eq!(guard.handle(Event::Tick, 119), None);
        assert_eq!(guard.handle(Event::Tick, 120), restore_effect());
        assert_eq!(
            guard.handle(
                Event::RestoreResult {
                    generation: 8,
                    transaction: 11,
                    result: RestoreResult::Complete,
                },
                121
            ),
            None
        );
        assert_eq!(guard.handle(disarm(11, 2), 122), None);
        assert!(matches!(guard.state(), State::RestorePending { .. }));
    }

    #[test]
    fn disarm_after_complete_restore_acknowledges() {
        let mut guard = GuardLoop::new(100);
        guard.handle(arm(), 10);
        assert_eq!(guard.handle(Event::Tick, 110), restore_effect());
        guard.handle(reply(RestoreResult::Complete), 111);
        assert_eq!(guard.handle(Event::Tick, 500), None);
        assert_eq!(
            guard.handle(disarm(11, 1), 501),
            Some(Effect::DisarmAck {
                generation: 7,
                transaction: 11,
                sequence: 1,
            })
        );
        assert_eq!(guard.state(), State::Idle);
        assert_eq!(guard.handle(disarm(11, 1), 502), None);
        assert_eq!(guard.handle(arm(), 503), None);
    }

    #[test]
    fn disarm_before_restore_and_sequence_validation() {
        let mut guard = GuardLoop::new(100);
        guard.handle(arm(), 10);
        guard.handle(heartbeat(7, 5), 20);
        assert_eq!(guard.handle(disarm(11, 5), 21), None);
        assert_eq!(guard.handle(disarm(12, 6), 22), None);
        assert_eq!(
            guard.handle(disarm(11, 6), 23),
            Some(Effect::DisarmAck {
                generation: 7,
                transaction: 11,
                sequence: 6,
            })
        );
        assert_eq!(guard.handle(Event::Tick, 500), None);
    }

    #[test]
    fn expired_deadline_cannot_be_revived_by_heartbeat_or_disarm() {
        for event in [heartbeat(7, 1), disarm(11, 1)] {
            let mut guard = GuardLoop::new(100);
            guard.handle(arm(), 10);
            assert_eq!(guard.handle(event, 110), restore_effect());
        }
    }

    #[test]
    fn restore_now_is_bound_and_complete_is_terminal() {
        let mut guard = GuardLoop::new(100);
        guard.handle(arm(), 10);
        guard.handle(reply(RestoreResult::Complete), 11);
        let restore = Event::Message(Message::RestoreNow {
            generation: 7,
            sequence: 1,
        });
        assert_eq!(guard.handle(restore.clone(), 12), restore_effect());
        guard.handle(reply(RestoreResult::Complete), 13);
        assert_eq!(guard.handle(restore, 14), None);
        assert_eq!(
            guard.handle(
                Event::OwnerLost {
                    generation: 7,
                    transaction: 11
                },
                15
            ),
            None
        );
        assert!(matches!(guard.state(), State::Restored { .. }));
    }

    #[test]
    fn elapsed_time_does_not_overflow_or_move_backwards() {
        let mut guard = GuardLoop::new(100);
        guard.handle(arm(), u64::MAX - 100);
        guard.handle(heartbeat(7, 1), u64::MAX - 50);
        guard.handle(heartbeat(7, 2), 0);
        assert_eq!(guard.handle(Event::Tick, u64::MAX), None);
    }
}
