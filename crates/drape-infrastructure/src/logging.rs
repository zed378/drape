//! Pure, bounded logging data; the App owns sink and flush lifetime.

/// Maximum number of numeric counters in an event.
pub const MAX_COUNTERS: usize = 4;
/// Maximum free-text input size in UTF-8 bytes, checked before processing.
pub const MAX_FREE_TEXT_BYTES: usize = 1_024;
/// Calendar days retained, including the supplied current date.
pub const RETENTION_DAYS: u32 = 14;

/// Closed diagnostic vocabulary; never encode input values as event codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventCode {
    Startup,
    Shutdown,
    Recovery,
    Logging,
}

/// Closed outcomes without native error strings or user-provided details.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogOutcome {
    Succeeded,
    Failed,
    Pending,
    Dropped,
}

/// Validation failures carry no rejected text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogFieldError {
    TextTooLong,
    TooManyCounters,
}

/// A fixed-size record with no path, name, message or input-history field.
/// Counters describe aggregate diagnostic counts, never input coordinates/values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RedactedLogEvent {
    code: EventCode,
    outcome: LogOutcome,
    counters: [u32; MAX_COUNTERS],
    counter_count: usize,
}

impl RedactedLogEvent {
    /// Copies bounded aggregate counts without allocation.
    /// Returns `TooManyCounters` before copying if the slice exceeds the limit.
    pub fn new(
        code: EventCode,
        outcome: LogOutcome,
        counters: &[u32],
    ) -> Result<Self, LogFieldError> {
        if counters.len() > MAX_COUNTERS {
            return Err(LogFieldError::TooManyCounters);
        }
        let mut bounded = [0; MAX_COUNTERS];
        bounded[..counters.len()].copy_from_slice(counters);
        Ok(Self {
            code,
            outcome,
            counters: bounded,
            counter_count: counters.len(),
        })
    }

    /// Returns the closed event code.
    pub fn code(&self) -> EventCode {
        self.code
    }

    /// Returns the closed outcome.
    pub fn outcome(&self) -> LogOutcome {
        self.outcome
    }

    /// Returns only the supplied aggregate counters.
    pub fn counters(&self) -> &[u32] {
        &self.counters[..self.counter_count]
    }
}

/// Discards all nonempty free text, including names without recognizable syntax.
/// Returns a static marker; no input is copied, scanned or allocated.
/// Returns `TextTooLong` before further work for oversized UTF-8 input.
pub fn redact_free_text(text: &str) -> Result<&'static str, LogFieldError> {
    if text.len() > MAX_FREE_TEXT_BYTES {
        return Err(LogFieldError::TextTooLong);
    }
    Ok(if text.is_empty() { "" } else { "[redacted]" })
}

/// A validated Gregorian date supplied by the caller, without clock access.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LogDate {
    ordinal: u32,
    year: u16,
    month: u8,
    day: u8,
}

impl LogDate {
    /// Accepts years 1 through 9999 and valid month/day combinations.
    /// Invalid dates return `None` without allocation.
    pub fn new(year: u16, month: u8, day: u8) -> Option<Self> {
        if !(1..=9_999).contains(&year) || !(1..=12).contains(&month) {
            return None;
        }
        let leap =
            year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
        let months = [
            31,
            if leap { 29 } else { 28 },
            31,
            30,
            31,
            30,
            31,
            31,
            30,
            31,
            30,
            31,
        ];
        if day == 0 || day > months[usize::from(month - 1)] {
            return None;
        }
        let prior_year = u32::from(year - 1);
        let prior_months: u32 = months[..usize::from(month - 1)]
            .iter()
            .map(|&days| u32::from(days))
            .sum();
        Some(Self {
            ordinal: prior_year * 365 + prior_year / 4 - prior_year / 100
                + prior_year / 400
                + prior_months
                + u32::from(day),
            year,
            month,
            day,
        })
    }

    /// The daily log basename `drape-YYYY-MM-DD.log`; built from the date only.
    pub fn file_name(self) -> String {
        format!(
            "drape-{:04}-{:02}-{:02}.log",
            self.year, self.month, self.day
        )
    }

    fn from_log_name(name: &str) -> Option<Self> {
        if name.len() != 20 {
            return None;
        }
        let date = name
            .strip_prefix("drape-")?
            .strip_suffix(".log")?
            .as_bytes();
        if date[4] != b'-' || date[7] != b'-' {
            return None;
        }
        fn digits(bytes: &[u8]) -> Option<u16> {
            bytes.iter().try_fold(0, |value, byte| {
                byte.is_ascii_digit()
                    .then(|| value * 10 + u16::from(byte - b'0'))
            })
        }
        let year = digits(&date[..4])?;
        let month = u8::try_from(digits(&date[5..7])?).ok()?;
        let day = u8::try_from(digits(&date[8..])?).ok()?;
        Self::new(year, month, day)
    }
}

/// Lazily plans expired `drape-YYYY-MM-DD.log` basenames; performs no deletion.
/// Keeps today and the previous 13 dates, all future dates (clock skew), and
/// every unknown/malformed name. Full paths are deliberately not recognized.
/// The sink must supply basenames from its own log directory only.
pub fn retention_deletions<'a>(
    names: &'a [&'a str],
    now: LogDate,
) -> impl Iterator<Item = &'a str> + 'a {
    names.iter().copied().filter(move |name| {
        LogDate::from_log_name(name)
            .is_some_and(|date| now.ordinal.saturating_sub(date.ordinal) >= RETENTION_DAYS)
    })
}

/// An observable overflow; callers must continue recovery independently.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueError {
    Full,
}

/// Single-owner FIFO with inline storage, no locks or heap allocation.
/// Capacity is fixed at construction; a zero-capacity queue always returns Full.
pub struct LogQueue<const N: usize> {
    entries: [Option<RedactedLogEvent>; N],
    head: usize,
    len: usize,
}

impl<const N: usize> LogQueue<N> {
    /// Creates an empty queue without allocation.
    pub const fn new() -> Self {
        Self {
            entries: [None; N],
            head: 0,
            len: 0,
        }
    }

    /// Enqueues immediately or returns `Full`; never waits for a consumer.
    pub fn push(&mut self, event: RedactedLogEvent) -> Result<(), QueueError> {
        if self.len == N {
            return Err(QueueError::Full);
        }
        self.entries[(self.head + self.len) % N] = Some(event);
        self.len += 1;
        Ok(())
    }

    /// Removes the oldest event, returning `None` immediately when empty.
    pub fn pop(&mut self) -> Option<RedactedLogEvent> {
        if self.len == 0 {
            return None;
        }
        let event = self.entries[self.head].take();
        self.head = (self.head + 1) % N;
        self.len -= 1;
        event
    }
}

impl<const N: usize> Default for LogQueue<N> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(count: u32) -> RedactedLogEvent {
        RedactedLogEvent::new(EventCode::Recovery, LogOutcome::Pending, &[count]).unwrap()
    }

    #[test]
    fn redacted_log_event_excludes_paths_names_and_input() {
        for text in [
            r"C:\Fixtures\x",
            r"\\Fixtures\share\x",
            "/Fixtures/profile-x/file.txt",
            "profile=FixtureUser",
            "FixtureUser",
            "input=private fixture value",
            "click x=42 y=16",
            "\r\nforged log entry",
            "Unicode fixture: \u{1f980}",
        ] {
            assert_eq!(redact_free_text(text), Ok("[redacted]"));
            assert!(!format!("{:?}", event(3)).contains(text));
        }
        assert_eq!(redact_free_text(""), Ok(""));
        assert_eq!(event(3).code(), EventCode::Recovery);
        assert_eq!(event(3).outcome(), LogOutcome::Pending);
        assert_eq!(event(3).counters(), &[3]);
    }

    #[test]
    fn rolling_log_retention_is_bounded_to_policy() {
        let names = [
            "drape-2026-11-24.log",
            "drape-2026-11-25.log",
            "drape-2026-11-26.log",
            "drape-2026-12-09.log",
            "drape-2026-12-10.log",
        ];
        let now = LogDate::new(2026, 12, 9).unwrap();
        assert_eq!(
            retention_deletions(&names, now).collect::<Vec<_>>(),
            &names[..2]
        );
        let leap = ["drape-2024-02-29.log", "drape-2024-03-01.log"];
        assert_eq!(
            retention_deletions(&leap, LogDate::new(2024, 3, 14).unwrap()).collect::<Vec<_>>(),
            &leap[..1]
        );
        let year = ["drape-2025-12-31.log", "drape-2026-01-01.log"];
        assert_eq!(
            retention_deletions(&year, LogDate::new(2026, 1, 14).unwrap()).collect::<Vec<_>>(),
            &year[..1]
        );
    }

    #[test]
    fn log_queue_full_does_not_block_recovery() {
        let mut queue = LogQueue::<2>::new();
        assert_eq!(queue.pop(), None);
        assert_eq!(queue.push(event(1)), Ok(()));
        assert_eq!(queue.push(event(2)), Ok(()));
        for _ in 0..1_000 {
            assert_eq!(queue.push(event(3)), Err(QueueError::Full));
        }
        assert_eq!(queue.pop(), Some(event(1)));
        assert_eq!(queue.push(event(3)), Ok(()));
        assert_eq!(queue.pop(), Some(event(2)));
        assert_eq!(queue.pop(), Some(event(3)));
        assert_eq!(queue.pop(), None);
        assert_eq!(LogQueue::<0>::new().push(event(1)), Err(QueueError::Full));
        assert_eq!(LogQueue::<0>::new().pop(), None);
    }

    #[test]
    fn oversized_log_fields_are_rejected_before_allocation() {
        let oversized = [b'x'; MAX_FREE_TEXT_BYTES + 1];
        let text = std::str::from_utf8(&oversized).unwrap();
        assert_eq!(redact_free_text(text), Err(LogFieldError::TextTooLong));
        assert_eq!(
            redact_free_text(&text[..MAX_FREE_TEXT_BYTES]),
            Ok("[redacted]")
        );
        let counters = [0; MAX_COUNTERS + 1];
        assert_eq!(
            RedactedLogEvent::new(EventCode::Recovery, LogOutcome::Failed, &counters),
            Err(LogFieldError::TooManyCounters)
        );
        assert!(
            RedactedLogEvent::new(
                EventCode::Recovery,
                LogOutcome::Failed,
                &counters[..MAX_COUNTERS]
            )
            .is_ok()
        );
        assert!(RedactedLogEvent::new(EventCode::Startup, LogOutcome::Succeeded, &[]).is_ok());
    }

    #[test]
    fn unparseable_log_names_are_never_deleted() {
        let names = [
            "unrelated-2000-01-01.log",
            "drape-2000-02-30.log",
            "drape-1900-02-29.log",
            "drape-0000-01-01.log",
            "drape-2000-00-01.log",
            "drape-2000-13-01.log",
            "drape-2000-01-00.log",
            "drape-2000-1-01.log",
            "drape-2000-01-01.log.bak",
            "../drape-2000-01-01.log",
            r"C:\Fixtures\drape-2000-01-01.log",
            "drape-\u{00e9}000-01-01.log",
            "",
        ];
        assert_eq!(
            retention_deletions(&names, LogDate::new(2026, 12, 9).unwrap()).count(),
            0
        );
        assert!(LogDate::new(10_000, 1, 1).is_none());
        assert!(LogDate::new(2000, 2, 29).is_some());
        assert_eq!(
            retention_deletions(&names, LogDate::new(1, 1, 1).unwrap()).count(),
            0
        );
    }
}
