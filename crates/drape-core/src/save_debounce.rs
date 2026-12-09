//! Pure save scheduling using caller-supplied `Clock::now()` timestamps.
//!
//! App must restore the desktop before requesting shutdown persistence. No method
//! here waits or performs I/O. Capture the requested snapshot before allowing more
//! edits, acknowledge its start, then report completion exactly once. An outstanding
//! request reserves the single writer even before `save_started` is acknowledged.

use crate::TimestampMillis;

/// Quiet period after the most recent change.
pub const DEBOUNCE_MS: i64 = 500;
/// Five seconds bounds starvation during continuous editing (excluding active I/O).
pub const MAX_DELAY_MS: i64 = 5_000;
/// Fixed retry spacing bounds retry frequency without exponential starvation.
pub const RETRY_DELAY_MS: i64 = 500;

/// Identifies the latest dirty revision included in a requested snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SaveRequest {
    pub revision: u64,
}

/// App classifies the persistence outcome before returning it to the scheduler.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveFailure {
    /// The write is known not to have committed; retry is safe.
    Retryable,
    /// Namespace commitment is unknown; further writes require reconciliation.
    ReconciliationRequired,
}

#[derive(Debug, Clone, Copy)]
struct Dirty {
    first: TimestampMillis,
    last: TimestampMillis,
}

#[derive(Debug)]
struct Active {
    request: SaveRequest,
    dirty: Dirty,
    started: bool,
}

#[derive(Debug, Default)]
enum Retry {
    #[default]
    None,
    AwaitingObservation,
    Waiting(TimestampMillis),
    Blocked,
}

/// Single-owner scheduler; timestamps are clamped to the greatest observed value.
///
/// Rollback pauses elapsed time until the supplied clock catches up. At the
/// timestamp ceiling an unelapsed interval stays pending for shutdown flush.
/// Revisions saturate; dirty batches are tracked separately so saturation cannot
/// erase edits. Callbacks must be delivered exactly once, particularly for retries
/// of the same revision. Recreate only after explicit reconciliation when blocked.
#[derive(Debug, Default)]
pub struct SaveDebouncer {
    revision: u64,
    previous_now: Option<TimestampMillis>,
    dirty: Option<Dirty>,
    active: Option<Active>,
    retry: Retry,
}

impl SaveDebouncer {
    /// Records a change without accessing a clock or starting persistence.
    pub fn mark_dirty(&mut self, now: TimestampMillis) {
        let now = self.observe(now);
        self.revision = self.revision.saturating_add(1);
        match &mut self.dirty {
            Some(dirty) => dirty.last = now,
            None => {
                self.dirty = Some(Dirty {
                    first: now,
                    last: now,
                })
            }
        }
    }

    /// Reserves a save when quiet, starved, or due for a safe retry.
    ///
    /// Completion has no timestamp, so a failure's retry interval starts at the
    /// first subsequent timestamped call. Retry timing overrides edit debounce;
    /// ongoing edits cannot postpone retries. Repeated polling cannot busy-loop.
    pub fn poll(&mut self, now: TimestampMillis) -> Option<SaveRequest> {
        let now = self.observe(now);
        if self.active.is_some() {
            return None;
        }
        let dirty = self.dirty?;
        let due = match self.retry {
            Retry::None => {
                now.0.saturating_sub(dirty.last.0) >= DEBOUNCE_MS
                    || now.0.saturating_sub(dirty.first.0) >= MAX_DELAY_MS
            }
            Retry::Waiting(since) => now.0.saturating_sub(since.0) >= RETRY_DELAY_MS,
            Retry::AwaitingObservation | Retry::Blocked => false,
        };
        if due { self.reserve() } else { None }
    }

    /// Acknowledges the reserved revision; false means a stale or duplicate start.
    pub fn save_started(&mut self, revision: u64) -> bool {
        let Some(active) = &mut self.active else {
            return false;
        };
        if active.request.revision != revision || active.started {
            return false;
        }
        active.started = true;
        true
    }

    /// Completes a started revision; invalid callbacks leave all state unchanged.
    /// Newer edits remain pending on success; failure restores the unsaved batch.
    pub fn save_finished(&mut self, revision: u64, result: Result<(), SaveFailure>) -> bool {
        if !self
            .active
            .as_ref()
            .is_some_and(|active| active.request.revision == revision && active.started)
        {
            return false;
        }
        let Some(active) = self.active.take() else {
            return false;
        };
        if let Err(failure) = result {
            match &mut self.dirty {
                Some(dirty) => dirty.first = active.dirty.first,
                None => self.dirty = Some(active.dirty),
            }
            self.retry = match failure {
                SaveFailure::Retryable => Retry::AwaitingObservation,
                SaveFailure::ReconciliationRequired => Retry::Blocked,
            };
        }
        true
    }

    /// Called by App only AFTER desktop restoration; bypasses debounce and retry.
    /// Never waits or overlaps an active save. If edits arrived during that save,
    /// call again after completion. Indeterminate writes remain blocked even here.
    pub fn shutdown_flush(&mut self, now: TimestampMillis) -> Option<SaveRequest> {
        self.observe(now);
        if self.active.is_some() || matches!(self.retry, Retry::Blocked) {
            None
        } else {
            self.reserve()
        }
    }

    fn observe(&mut self, now: TimestampMillis) -> TimestampMillis {
        let now = self.previous_now.map_or(now, |previous| previous.max(now));
        self.previous_now = Some(now);
        if matches!(self.retry, Retry::AwaitingObservation) {
            self.retry = Retry::Waiting(now);
        }
        now
    }

    fn reserve(&mut self) -> Option<SaveRequest> {
        let dirty = self.dirty.take()?;
        let request = SaveRequest {
            revision: self.revision,
        };
        self.active = Some(Active {
            request,
            dirty,
            started: false,
        });
        self.retry = Retry::None;
        Some(request)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(value: i64) -> TimestampMillis {
        TimestampMillis(value)
    }

    fn finish_ok(debouncer: &mut SaveDebouncer, request: SaveRequest) {
        assert!(debouncer.save_started(request.revision));
        assert!(debouncer.save_finished(request.revision, Ok(())));
    }

    #[test]
    fn rapid_changes_coalesce_into_one_save_after_quiet_period() {
        let mut debouncer = SaveDebouncer::default();
        assert_eq!(debouncer.poll(at(0)), None);
        for now in [0, 100, 200] {
            debouncer.mark_dirty(at(now));
        }
        assert_eq!(debouncer.poll(at(699)), None);
        let request = debouncer.poll(at(700)).unwrap();
        assert_eq!(request.revision, 3);
        assert_eq!(debouncer.poll(at(701)), None);
        finish_ok(&mut debouncer, request);
        assert_eq!(debouncer.poll(at(10_000)), None);
    }

    #[test]
    fn continuous_changes_are_saved_by_max_delay() {
        let mut debouncer = SaveDebouncer::default();
        for now in (0..MAX_DELAY_MS).step_by(100) {
            debouncer.mark_dirty(at(now));
            assert_eq!(debouncer.poll(at(now)), None);
        }
        debouncer.mark_dirty(at(MAX_DELAY_MS));
        let request = debouncer.poll(at(MAX_DELAY_MS)).unwrap();
        finish_ok(&mut debouncer, request);
        debouncer.mark_dirty(at(MAX_DELAY_MS + 1));
        assert_eq!(debouncer.poll(at(MAX_DELAY_MS + 1)), None);
    }

    #[test]
    fn change_during_save_schedules_exactly_one_follow_up() {
        let mut debouncer = SaveDebouncer::default();
        debouncer.mark_dirty(at(0));
        let first = debouncer.poll(at(500)).unwrap();
        assert!(debouncer.save_started(first.revision));
        debouncer.mark_dirty(at(600));
        debouncer.mark_dirty(at(700));
        assert_eq!(debouncer.poll(at(1_200)), None);
        assert!(debouncer.save_finished(first.revision, Ok(())));
        let follow_up = debouncer.poll(at(1_200)).unwrap();
        assert_eq!(follow_up.revision, 3);
        finish_ok(&mut debouncer, follow_up);
        assert_eq!(debouncer.poll(at(10_000)), None);
    }

    #[test]
    fn failed_save_stays_dirty_and_retries_after_delay() {
        let mut debouncer = SaveDebouncer::default();
        debouncer.mark_dirty(at(0));
        let request = debouncer.poll(at(500)).unwrap();
        assert!(debouncer.save_started(request.revision));
        assert!(debouncer.save_finished(request.revision, Err(SaveFailure::Retryable)));
        assert_eq!(debouncer.poll(at(10_000)), None);
        debouncer.mark_dirty(at(10_100));
        assert_eq!(debouncer.poll(at(10_000 + RETRY_DELAY_MS - 1)), None);
        let retry = debouncer.poll(at(10_000 + RETRY_DELAY_MS)).unwrap();
        assert_eq!(retry.revision, 2);
        assert!(debouncer.save_started(retry.revision));
        assert!(debouncer.save_finished(retry.revision, Err(SaveFailure::Retryable)));
        assert_eq!(debouncer.poll(at(10_500)), None);
        assert_eq!(debouncer.poll(at(10_999)), None);
        let retry = debouncer.poll(at(11_000)).unwrap();
        finish_ok(&mut debouncer, retry);
        assert_eq!(debouncer.poll(at(20_000)), None);
    }

    #[test]
    fn shutdown_flush_saves_immediately_when_dirty() {
        let mut debouncer = SaveDebouncer::default();
        assert_eq!(debouncer.shutdown_flush(at(0)), None);
        debouncer.mark_dirty(at(1));
        let first = debouncer.shutdown_flush(at(1)).unwrap();
        debouncer.mark_dirty(at(2));
        assert_eq!(debouncer.shutdown_flush(at(2)), None);
        finish_ok(&mut debouncer, first);
        let last = debouncer.shutdown_flush(at(2)).unwrap();
        finish_ok(&mut debouncer, last);
        assert_eq!(debouncer.shutdown_flush(at(2)), None);
    }

    #[test]
    fn clock_rollback_does_not_fire_early_or_lose_changes() {
        let mut debouncer = SaveDebouncer::default();
        debouncer.mark_dirty(at(1_000));
        assert_eq!(debouncer.poll(at(1_400)), None);
        debouncer.mark_dirty(at(100));
        assert_eq!(debouncer.poll(at(1_899)), None);
        let first = debouncer.poll(at(1_900)).unwrap();
        finish_ok(&mut debouncer, first);
        assert_eq!(debouncer.poll(at(0)), None);
        debouncer.mark_dirty(at(0));
        assert_eq!(debouncer.poll(at(2_399)), None);
        let follow_up = debouncer.poll(at(2_400)).unwrap();
        finish_ok(&mut debouncer, follow_up);
        assert_eq!(debouncer.poll(at(0)), None);
    }

    #[test]
    fn stale_or_out_of_order_callbacks_do_not_release_the_writer() {
        let mut debouncer = SaveDebouncer::default();
        debouncer.mark_dirty(at(0));
        let request = debouncer.poll(at(500)).unwrap();
        assert!(!debouncer.save_finished(request.revision, Ok(())));
        assert!(!debouncer.save_started(request.revision + 1));
        assert!(debouncer.save_started(request.revision));
        assert!(!debouncer.save_started(request.revision));
        assert!(!debouncer.save_finished(request.revision + 1, Ok(())));
        assert_eq!(debouncer.poll(at(5_000)), None);
        assert!(debouncer.save_finished(request.revision, Ok(())));
        assert!(!debouncer.save_finished(request.revision, Err(SaveFailure::Retryable)));
        assert_eq!(debouncer.poll(at(10_000)), None);
    }

    #[test]
    fn indeterminate_write_blocks_retries_and_shutdown_until_reconciliation() {
        let mut debouncer = SaveDebouncer::default();
        debouncer.mark_dirty(at(0));
        let request = debouncer.poll(at(500)).unwrap();
        assert!(debouncer.save_started(request.revision));
        assert!(
            debouncer.save_finished(request.revision, Err(SaveFailure::ReconciliationRequired))
        );
        debouncer.mark_dirty(at(10_000));
        assert_eq!(debouncer.poll(at(20_000)), None);
        assert_eq!(debouncer.shutdown_flush(at(20_000)), None);
    }

    #[test]
    fn timestamp_and_revision_extremes_preserve_pending_changes() {
        let mut debouncer = SaveDebouncer::default();
        debouncer.mark_dirty(at(i64::MIN));
        let request = debouncer.poll(at(i64::MAX - 100)).unwrap();
        finish_ok(&mut debouncer, request);
        debouncer.revision = u64::MAX;
        debouncer.mark_dirty(at(i64::MAX - 100));
        assert_eq!(debouncer.poll(at(i64::MAX)), None);
        let request = debouncer.shutdown_flush(at(i64::MAX)).unwrap();
        assert_eq!(request.revision, u64::MAX);
        debouncer.mark_dirty(at(i64::MAX));
        finish_ok(&mut debouncer, request);
        let follow_up = debouncer.shutdown_flush(at(i64::MAX)).unwrap();
        finish_ok(&mut debouncer, follow_up);
        assert_eq!(debouncer.poll(at(i64::MAX)), None);
    }
}
