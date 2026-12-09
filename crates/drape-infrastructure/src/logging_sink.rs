//! Bounded redacted log sink behind an injected store.

use crate::logging::{
    EventCode, LogDate, LogOutcome, LogQueue, RedactedLogEvent, retention_deletions,
};

/// Provisional daily limit, including the reserved overflow notice.
pub const MAX_FILE_BYTES: usize = 1_048_576;
// Fits a u64 timestamp and usize drop count on supported targets.
const DROP_NOTICE_BYTES: usize = 96;

/// An atomic append either persisted the entire line or reached its byte limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppendOutcome {
    Written,
    Full,
}

/// Local log-directory operations, implemented later by a Shell adapter.
///
/// Calls must return promptly without waiting for retries or contended locks.
/// Implementations must bound directory enumeration before allocating names and
/// reject paths, links and entries outside the dedicated log directory. Append
/// enforces `limit` against the existing file length atomically, including after
/// restart: Full leaves the file unchanged, and Written appends all bytes.
/// Errors are not retried, including indeterminate/partial native writes.
pub trait LogFileStore {
    type Error;

    fn append(
        &mut self,
        name: &str,
        bytes: &[u8],
        limit: usize,
    ) -> Result<AppendOutcome, Self::Error>;
    fn list_names(&mut self) -> Result<Vec<String>, Self::Error>;
    fn delete(&mut self, name: &str) -> Result<(), Self::Error>;
}

/// Formats only the closed vocabulary and numeric aggregates, never Debug text.
pub fn format_line(event: &RedactedLogEvent, timestamp_millis: u64) -> String {
    let code = match event.code() {
        EventCode::Startup => "startup",
        EventCode::Shutdown => "shutdown",
        EventCode::Recovery => "recovery",
        EventCode::Logging => "logging",
    };
    let outcome = match event.outcome() {
        LogOutcome::Succeeded => "succeeded",
        LogOutcome::Failed => "failed",
        LogOutcome::Pending => "pending",
        LogOutcome::Dropped => "dropped",
    };
    let mut line = format!("{timestamp_millis} {code} {outcome}");
    for counter in event.counters() {
        line.push(' ');
        line.push_str(&counter.to_string());
    }
    line.push('\n');
    line
}

/// Per-drain event counts; failed also counts retention/notice operation errors.
/// Written excludes the overflow notice. Dropped events were not attempted.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SinkReport {
    pub written: usize,
    pub dropped: usize,
    pub failed: usize,
}

/// A single-owner sink; App must drain it outside hooks and recovery paths.
///
/// Dates advance monotonically. Events for earlier dates are dropped without
/// store access, so clock rollback cannot repeat retention or overflow notices
/// and bookkeeping stays constant-sized. Notice deduplication is per sink
/// lifetime; the atomic store limit applies across sink lifetimes as well.
pub struct LogSink<S: LogFileStore> {
    store: S,
    latest_file: Option<String>,
    full: bool,
    notice_attempted: bool,
}

impl<S: LogFileStore> LogSink<S> {
    pub fn new(store: S) -> Self {
        Self {
            store,
            latest_file: None,
            full: false,
            notice_attempted: false,
        }
    }

    pub fn into_store(self) -> S {
        self.store
    }

    /// Consumes every queued event once, with no retry loop or waiting.
    /// The first overflowing drain records its drop count once; later drops are
    /// observable in reports but cannot append another notice on that date.
    pub fn drain<const N: usize>(
        &mut self,
        queue: &mut LogQueue<N>,
        date: LogDate,
        now: u64,
    ) -> SinkReport {
        let mut report = SinkReport::default();
        let name = daily_file_name(date);
        if self
            .latest_file
            .as_ref()
            .is_some_and(|latest| name < *latest)
        {
            while queue.pop().is_some() {
                report.dropped += 1;
            }
            return report;
        }
        if self.latest_file.as_ref() != Some(&name) {
            self.latest_file = Some(name.clone());
            self.full = false;
            self.notice_attempted = false;
            match self.store.list_names() {
                Ok(names) => {
                    let names: Vec<_> = names.iter().map(String::as_str).collect();
                    for expired in retention_deletions(&names, date) {
                        if self.store.delete(expired).is_err() {
                            report.failed += 1;
                        }
                    }
                }
                Err(_) => report.failed += 1,
            }
        }
        while let Some(event) = queue.pop() {
            if self.full {
                report.dropped += 1;
                continue;
            }
            let line = format_line(&event, now);
            match self
                .store
                .append(&name, line.as_bytes(), MAX_FILE_BYTES - DROP_NOTICE_BYTES)
            {
                Ok(AppendOutcome::Written) => report.written += 1,
                Ok(AppendOutcome::Full) => {
                    self.full = true;
                    report.dropped += 1;
                }
                Err(_) => report.failed += 1,
            }
        }
        if report.dropped > 0 && !self.notice_attempted {
            self.notice_attempted = true;
            let notice = format!("{now} logging dropped dropped={}\n", report.dropped);
            if !matches!(
                self.store.append(&name, notice.as_bytes(), MAX_FILE_BYTES),
                Ok(AppendOutcome::Written)
            ) {
                report.failed += 1;
            }
        }
        report
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logging::{EventCode, LogOutcome};
    use std::collections::BTreeMap;

    #[derive(Default)]
    struct FakeStore {
        files: BTreeMap<String, Vec<u8>>,
        deleted: Vec<String>,
        listings: usize,
        appends: usize,
        fail_append: bool,
        fail_list: bool,
        fail_delete: bool,
    }

    impl LogFileStore for FakeStore {
        type Error = ();

        fn append(&mut self, name: &str, bytes: &[u8], limit: usize) -> Result<AppendOutcome, ()> {
            self.appends += 1;
            if self.fail_append {
                return Err(());
            }
            let file = self.files.entry(name.to_owned()).or_default();
            if file.len().saturating_add(bytes.len()) > limit {
                return Ok(AppendOutcome::Full);
            }
            file.extend_from_slice(bytes);
            Ok(AppendOutcome::Written)
        }

        fn list_names(&mut self) -> Result<Vec<String>, ()> {
            self.listings += 1;
            if self.fail_list {
                return Err(());
            }
            Ok(self.files.keys().cloned().collect())
        }

        fn delete(&mut self, name: &str) -> Result<(), ()> {
            if self.fail_delete {
                return Err(());
            }
            self.files.remove(name);
            self.deleted.push(name.to_owned());
            Ok(())
        }
    }

    fn date(day: u8) -> LogDate {
        LogDate::new(2026, 12, day).unwrap()
    }

    fn event() -> RedactedLogEvent {
        RedactedLogEvent::new(EventCode::Recovery, LogOutcome::Pending, &[7, 11]).unwrap()
    }

    fn queue<const N: usize>(count: usize) -> LogQueue<N> {
        let mut queue = LogQueue::new();
        for _ in 0..count {
            queue.push(event()).unwrap();
        }
        queue
    }

    #[test]
    fn lines_contain_only_codes_outcomes_and_counters() {
        for (code, code_text) in [
            (EventCode::Startup, "startup"),
            (EventCode::Shutdown, "shutdown"),
            (EventCode::Recovery, "recovery"),
            (EventCode::Logging, "logging"),
        ] {
            for (outcome, outcome_text) in [
                (LogOutcome::Succeeded, "succeeded"),
                (LogOutcome::Failed, "failed"),
                (LogOutcome::Pending, "pending"),
                (LogOutcome::Dropped, "dropped"),
            ] {
                let event = RedactedLogEvent::new(code, outcome, &[0, u32::MAX]).unwrap();
                let line = format_line(&event, u64::MAX);
                assert_eq!(
                    line,
                    format!("{} {code_text} {outcome_text} 0 {}\n", u64::MAX, u32::MAX)
                );
                assert!(line.is_ascii());
                assert_eq!(line.lines().count(), 1);
            }
        }
        let event = RedactedLogEvent::new(EventCode::Startup, LogOutcome::Succeeded, &[]).unwrap();
        assert_eq!(format_line(&event, 0), "0 startup succeeded\n");
    }

    #[test]
    fn daily_file_name_comes_from_date_only() {
        let mut sink = LogSink::new(FakeStore::default());
        for (day, now) in [(9, 0), (10, u64::MAX)] {
            assert_eq!(sink.drain(&mut queue::<2>(2), date(day), now).written, 2);
        }
        assert_eq!(
            sink.store
                .files
                .keys()
                .map(String::as_str)
                .collect::<Vec<_>>(),
            ["drape-2026-12-09.log", "drape-2026-12-10.log"]
        );
        for day in [
            LogDate::new(1, 1, 1).unwrap(),
            LogDate::new(2000, 2, 29).unwrap(),
            LogDate::new(9999, 12, 31).unwrap(),
        ] {
            let mut sink = LogSink::new(FakeStore::default());
            assert_eq!(sink.drain(&mut queue::<1>(1), day, 1).written, 1);
        }
    }

    #[test]
    fn per_file_cap_drops_and_reports_once() {
        let name = "drape-2026-12-09.log";
        let mut store = FakeStore::default();
        store.files.insert(
            name.to_owned(),
            vec![b'x'; MAX_FILE_BYTES - DROP_NOTICE_BYTES - format_line(&event(), 1).len()],
        );
        let mut sink = LogSink::new(store);
        assert_eq!(
            sink.drain(&mut queue::<4>(4), date(9), 1),
            SinkReport {
                written: 1,
                dropped: 3,
                failed: 0
            }
        );
        let first_size = sink.store.files[name].len();
        assert_eq!(
            sink.drain(&mut queue::<2>(2), date(9), 1),
            SinkReport {
                written: 0,
                dropped: 2,
                failed: 0
            }
        );
        assert_eq!(sink.store.files[name].len(), first_size);
        assert!(first_size <= MAX_FILE_BYTES);
        let text = String::from_utf8_lossy(&sink.store.files[name]);
        assert!(text.ends_with("1 logging dropped dropped=3\n"));
        assert_eq!(text.matches("dropped=").count(), 1);
        assert_eq!(sink.store.appends, 3);
        assert_eq!(sink.drain(&mut queue::<1>(1), date(10), 2).written, 1);
        assert_eq!(sink.drain(&mut queue::<1>(1), date(9), 3).dropped, 1);
        assert_eq!(sink.store.listings, 2);
    }

    #[test]
    fn retention_deletes_only_own_expired_files() {
        let mut store = FakeStore::default();
        let names = [
            "drape-2026-11-25.log",
            "drape-2026-11-26.log",
            "drape-2026-12-10.log",
            "other-2000-01-01.log",
            "drape-2000-02-30.log",
            "../drape-2000-01-01.log",
            "drape-2000-01-01.log.bak",
        ];
        for name in names {
            store.files.insert(name.to_owned(), Vec::new());
        }
        let mut sink = LogSink::new(store);
        assert_eq!(
            sink.drain(&mut queue::<0>(0), date(9), 0),
            SinkReport::default()
        );
        sink.drain(&mut queue::<0>(0), date(9), 0);
        assert_eq!(sink.store.deleted, ["drape-2026-11-25.log"]);
        assert_eq!(sink.store.listings, 1);
        for name in &names[1..] {
            assert!(sink.store.files.contains_key(*name));
        }
        sink.drain(&mut queue::<0>(0), date(10), 0);
        assert_eq!(
            sink.store.deleted,
            ["drape-2026-11-25.log", "drape-2026-11-26.log"]
        );
    }

    #[test]
    fn store_errors_are_reported_not_panicked() {
        let mut sink = LogSink::new(FakeStore {
            fail_append: true,
            fail_list: true,
            ..FakeStore::default()
        });
        let mut events = queue::<2>(2);
        assert_eq!(
            sink.drain(&mut events, date(9), 0),
            SinkReport {
                written: 0,
                dropped: 0,
                failed: 3
            }
        );
        assert_eq!(events.pop(), None);
        assert_eq!(sink.drain(&mut queue::<0>(0), date(9), 0).failed, 0);
        assert_eq!(sink.store.listings, 1);
        let mut store = FakeStore {
            fail_delete: true,
            ..FakeStore::default()
        };
        store
            .files
            .insert("drape-2000-01-01.log".to_owned(), Vec::new());
        let mut sink = LogSink::new(store);
        assert_eq!(
            sink.drain(&mut queue::<1>(1), date(9), 0),
            SinkReport {
                written: 1,
                dropped: 0,
                failed: 1
            }
        );
        assert!(sink.store.files.contains_key("drape-2000-01-01.log"));
        let mut store = FakeStore::default();
        store.files.insert(
            "drape-2026-12-09.log".to_owned(),
            vec![b'x'; MAX_FILE_BYTES],
        );
        let mut sink = LogSink::new(store);
        assert_eq!(
            sink.drain(&mut queue::<2>(2), date(9), 0),
            SinkReport {
                written: 0,
                dropped: 2,
                failed: 1
            }
        );
        assert_eq!(sink.drain(&mut queue::<1>(1), date(9), 0).failed, 0);
    }
}
