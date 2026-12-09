//! Bounded portable codec for the version-one App/Guard message set.
#![forbid(unsafe_code)]

/// Provisional until the native IPC bound (`B_IPC`) is measured and reviewed.
pub const MAX_FRAME_BODY: usize = 64;
const MAGIC: [u8; 4] = *b"DRPG";
const PROTOCOL_VERSION: u16 = 1;
const HEADER_LEN: usize = 12;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Message {
    Arm {
        generation: u64,
        transaction: u64,
        challenge: [u8; 16],
    },
    ReadyAck {
        generation: u64,
        challenge: [u8; 16],
    },
    Heartbeat {
        generation: u64,
        sequence: u64,
    },
    Disarm {
        generation: u64,
        transaction: u64,
        sequence: u64,
    },
    DisarmAck {
        generation: u64,
        transaction: u64,
        sequence: u64,
    },
    RestoreNow {
        generation: u64,
        sequence: u64,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FrameError {
    Truncated,
    WrongMagic,
    UnknownVersion,
    UnknownKind,
    NonzeroFlags,
    OversizedBody,
    LengthMismatch,
    InvalidGeneration,
}

/// Encodes one fixed-shape command without accepting text or path data.
pub fn encode(message: &Message) -> Vec<u8> {
    let (kind, body) = match message {
        Message::Arm {
            generation,
            transaction,
            challenge,
        } => {
            let mut body = Vec::with_capacity(32);
            put_u64(&mut body, *generation);
            put_u64(&mut body, *transaction);
            body.extend_from_slice(challenge);
            (1, body)
        }
        Message::ReadyAck {
            generation,
            challenge,
        } => {
            let mut body = Vec::with_capacity(24);
            put_u64(&mut body, *generation);
            body.extend_from_slice(challenge);
            (2, body)
        }
        Message::Heartbeat {
            generation,
            sequence,
        } => (3, pair(*generation, *sequence)),
        Message::Disarm {
            generation,
            transaction,
            sequence,
        } => (4, triple(*generation, *transaction, *sequence)),
        Message::DisarmAck {
            generation,
            transaction,
            sequence,
        } => (5, triple(*generation, *transaction, *sequence)),
        Message::RestoreNow {
            generation,
            sequence,
        } => (6, pair(*generation, *sequence)),
    };
    let mut frame = Vec::with_capacity(HEADER_LEN + body.len());
    frame.extend_from_slice(&MAGIC);
    frame.extend_from_slice(&PROTOCOL_VERSION.to_le_bytes());
    frame.push(kind);
    frame.push(0);
    frame.extend_from_slice(&(body.len() as u32).to_le_bytes());
    frame.extend_from_slice(&body);
    frame
}

/// Decodes exactly one bounded frame; declared sizes are checked before body parsing.
pub fn decode(frame: &[u8]) -> Result<Message, FrameError> {
    if frame.len() < HEADER_LEN {
        return Err(FrameError::Truncated);
    }
    if frame[..4] != MAGIC {
        return Err(FrameError::WrongMagic);
    }
    if u16::from_le_bytes([frame[4], frame[5]]) != PROTOCOL_VERSION {
        return Err(FrameError::UnknownVersion);
    }
    let kind = frame[6];
    if !(1..=6).contains(&kind) {
        return Err(FrameError::UnknownKind);
    }
    if frame[7] != 0 {
        return Err(FrameError::NonzeroFlags);
    }
    let body_len = u32::from_le_bytes([frame[8], frame[9], frame[10], frame[11]]) as usize;
    if body_len > MAX_FRAME_BODY {
        return Err(FrameError::OversizedBody);
    }
    if frame.len() < HEADER_LEN + body_len {
        return Err(FrameError::Truncated);
    }
    if frame.len() > HEADER_LEN + body_len {
        return Err(FrameError::LengthMismatch);
    }
    let body = &frame[HEADER_LEN..];
    let expected = match kind {
        1 => 32,
        2 => 24,
        3 | 6 => 16,
        4 | 5 => 24,
        _ => unreachable!(),
    };
    if body.len() != expected {
        return Err(FrameError::LengthMismatch);
    }
    let generation = read_u64(body, 0);
    if generation == 0 {
        return Err(FrameError::InvalidGeneration);
    }
    Ok(match kind {
        1 => Message::Arm {
            generation,
            transaction: read_u64(body, 8),
            challenge: read_challenge(body, 16),
        },
        2 => Message::ReadyAck {
            generation,
            challenge: read_challenge(body, 8),
        },
        3 => Message::Heartbeat {
            generation,
            sequence: read_u64(body, 8),
        },
        4 => Message::Disarm {
            generation,
            transaction: read_u64(body, 8),
            sequence: read_u64(body, 16),
        },
        5 => Message::DisarmAck {
            generation,
            transaction: read_u64(body, 8),
            sequence: read_u64(body, 16),
        },
        6 => Message::RestoreNow {
            generation,
            sequence: read_u64(body, 8),
        },
        _ => unreachable!(),
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReplayError {
    InvalidGeneration,
    StaleGeneration,
    StaleSequence,
}

#[derive(Default)]
pub struct ReplayWindow {
    generation: Option<u64>,
    sequence: Option<u64>,
}

impl ReplayWindow {
    /// Accepts only a newer generation or a strictly increasing sequence in the current one.
    pub fn accept(&mut self, generation: u64, sequence: u64) -> Result<(), ReplayError> {
        if generation == 0 {
            return Err(ReplayError::InvalidGeneration);
        }
        match self.generation {
            Some(current) if generation < current => Err(ReplayError::StaleGeneration),
            Some(current) if generation == current => {
                if self.sequence.is_some_and(|last| sequence <= last) {
                    return Err(ReplayError::StaleSequence);
                }
                self.sequence = Some(sequence);
                Ok(())
            }
            _ => {
                self.generation = Some(generation);
                self.sequence = Some(sequence);
                Ok(())
            }
        }
    }
}

fn put_u64(out: &mut Vec<u8>, value: u64) {
    out.extend_from_slice(&value.to_le_bytes());
}
fn pair(a: u64, b: u64) -> Vec<u8> {
    let mut out = Vec::with_capacity(16);
    put_u64(&mut out, a);
    put_u64(&mut out, b);
    out
}
fn triple(a: u64, b: u64, c: u64) -> Vec<u8> {
    let mut out = Vec::with_capacity(24);
    put_u64(&mut out, a);
    put_u64(&mut out, b);
    put_u64(&mut out, c);
    out
}
fn read_u64(input: &[u8], offset: usize) -> u64 {
    u64::from_le_bytes(
        input[offset..offset + 8]
            .try_into()
            .expect("validated fixed field"),
    )
}
fn read_challenge(input: &[u8], offset: usize) -> [u8; 16] {
    input[offset..offset + 16]
        .try_into()
        .expect("validated fixed field")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn messages() -> [Message; 6] {
        [
            Message::Arm {
                generation: 1,
                transaction: 2,
                challenge: [3; 16],
            },
            Message::ReadyAck {
                generation: 1,
                challenge: [4; 16],
            },
            Message::Heartbeat {
                generation: 1,
                sequence: 1,
            },
            Message::Disarm {
                generation: 1,
                transaction: 2,
                sequence: 3,
            },
            Message::DisarmAck {
                generation: 1,
                transaction: 2,
                sequence: 3,
            },
            Message::RestoreNow {
                generation: 1,
                sequence: 4,
            },
        ]
    }

    #[test]
    fn every_message_round_trips() {
        for message in messages() {
            assert_eq!(decode(&encode(&message)), Ok(message));
        }
    }

    #[test]
    fn oversized_length_is_rejected_before_allocation() {
        let mut frame = vec![0; HEADER_LEN];
        frame[..4].copy_from_slice(&MAGIC);
        frame[4..6].copy_from_slice(&PROTOCOL_VERSION.to_le_bytes());
        frame[6] = 1;
        frame[8..12].copy_from_slice(&((MAX_FRAME_BODY as u32) + 1).to_le_bytes());
        assert_eq!(decode(&frame), Err(FrameError::OversizedBody));
    }

    #[test]
    fn truncated_frames_are_rejected_at_every_length() {
        let frame = encode(&messages()[0]);
        for length in 0..frame.len() {
            assert_eq!(decode(&frame[..length]), Err(FrameError::Truncated));
        }
    }

    #[test]
    fn unknown_version_kind_and_flags_are_rejected() {
        let frame = encode(&messages()[0]);
        let mut changed = frame.clone();
        changed[4] = 2;
        assert_eq!(decode(&changed), Err(FrameError::UnknownVersion));
        let mut changed = frame.clone();
        changed[6] = u8::MAX;
        assert_eq!(decode(&changed), Err(FrameError::UnknownKind));
        let mut changed = frame;
        changed[7] = 1;
        assert_eq!(decode(&changed), Err(FrameError::NonzeroFlags));
    }

    #[test]
    fn wrong_magic_and_zero_generation_are_rejected() {
        let frame = encode(&messages()[0]);
        let mut changed = frame.clone();
        changed[0] ^= 1;
        assert_eq!(decode(&changed), Err(FrameError::WrongMagic));
        let mut changed = frame;
        changed[HEADER_LEN..HEADER_LEN + 8].fill(0);
        assert_eq!(decode(&changed), Err(FrameError::InvalidGeneration));
    }

    #[test]
    fn trailing_bytes_are_rejected() {
        let mut frame = encode(&messages()[0]);
        frame.push(0);
        assert_eq!(decode(&frame), Err(FrameError::LengthMismatch));
    }

    #[test]
    fn replayed_and_stale_generation_messages_are_rejected() {
        let mut window = ReplayWindow::default();
        assert_eq!(window.accept(2, 5), Ok(()));
        assert_eq!(window.accept(2, 5), Err(ReplayError::StaleSequence));
        assert_eq!(window.accept(2, 4), Err(ReplayError::StaleSequence));
        assert_eq!(window.accept(1, 6), Err(ReplayError::StaleGeneration));
        assert_eq!(window.accept(3, 1), Ok(()));
        assert_eq!(window.accept(2, 9), Err(ReplayError::StaleGeneration));
    }
}
