# R1-05 save debounce implementation

Date: 2026-12-09
Role: core-engineer
Scope: `crates/drape-core/src/save_debounce.rs`; pure scheduling only.

## What changed

Implemented a pure `SaveDebouncer` with injected `TimestampMillis`, 500 ms trailing
debounce, a 5,000 ms maximum delay from the first pending edit, and one reserved or
started save at a time. Edits during a save form one pending follow-up batch.
Successful completion discards only the saved batch; failures retain unsaved data.
Retryable failures use a fixed 500 ms delay anchored at the next timestamped call
because `save_finished` has no timestamp argument. Retry timing overrides edit
debounce so continued edits cannot starve retries. A slow active save can exceed
the maximum scheduling delay; no overlapping writer is started to enforce it.

Indeterminate writes are classified as `ReconciliationRequired` and stop further
requests, including shutdown, per the persistence spec. App must reconcile before
recreating this scheduler. The scheduler does not interpret ConfigStore outcomes;
App must distinguish safe retry, successful commitment and indeterminate outcomes.
Invalid start/completion callbacks leave the active writer intact.

Shutdown bypasses debounce/retry delays, never waits, and preserves writer exclusion.
App must call it only after desktop restoration and call again after an active save
finishes if newer edits remain. This ordering is documented, not wired here.
Timestamps clamp to the greatest observation; elapsed-time subtraction and revision
increments saturate. Dirty batches are independent of revision equality, preserving
edits at counter exhaustion. Exactly-once completion delivery is required for retries
of the same revision and saturated revisions; revision is not a unique attempt ID.

Spec parity: the 500 ms save and synchronous shutdown requirements are represented
by pure requests; App/worker performs actual synchronous shutdown persistence.
Single-writer and indeterminate-write protections are preserved in scheduling.
No legacy integration or end-to-end parity is claimed.

## Named tests and observed results

Tests were written before production code. Initial RED: the filtered Cargo test
failed compilation with 24 errors for the absent new API/types/constants (including
the TimestampMillis import). GREEN: 9 passed, 0 failed; other tests were filtered.

- `rapid_changes_coalesce_into_one_save_after_quiet_period`
- `continuous_changes_are_saved_by_max_delay`
- `change_during_save_schedules_exactly_one_follow_up`
- `failed_save_stays_dirty_and_retries_after_delay`
- `shutdown_flush_saves_immediately_when_dirty`
- `clock_rollback_does_not_fire_early_or_lose_changes`
- `stale_or_out_of_order_callbacks_do_not_release_the_writer`
- `indeterminate_write_blocks_retries_and_shutdown_until_reconciliation`
- `timestamp_and_revision_extremes_preserve_pending_changes`

Commands use PowerShell with the following prefix (paths are repository-relative placeholders):

```powershell
$env:CARGO_HOME='<repo>/.tools/cargo'; $env:RUSTUP_HOME='<repo>/.tools/rustup'; $env:PATH="$env:CARGO_HOME/bin;$env:PATH";
```

Exact verification command suffixes after that prefix:

```powershell
rtk proxy cmd /c "scripts\cargo-windows.cmd test -p drape-core --locked save_debounce"
rtk proxy rustfmt --edition 2021 crates/drape-core/src/save_debounce.rs
cmd /c "scripts\cargo-windows.cmd test -p drape-core --locked save_debounce"
cmd /c "scripts\cargo-windows.cmd fmt -p drape-core -- --check"
cmd /c "scripts\cargo-windows.cmd clippy -p drape-core --all-targets --locked -- -D warnings"
cmd /c "scripts\cargo-windows.cmd fmt -p drape-core -- --check"
```

The first test invocation produced RED; the second produced the nine passing tests.
The standalone rustfmt command used edition 2021, leaving two differences against
the crate's formatting. The first format check reported those differences; after
correcting only those two locations, the final format check exited 0. Clippy exited
0, with `Finished dev profile`, and no Clippy diagnostics. The wrapper printed a
`vswhere.exe` resolution warning but continued and ran Cargo successfully. The GREEN
test build also reported an incremental-cache hard-link warning and copied instead.
No sandbox denial was observed. No dependencies or shared files were changed.

## Not tested

App wiring, real persistence, shutdown ordering, desktop restoration, native integration,
workspace gates, mutation checks and coverage have not been tested. All new test inputs
are synthetic in-memory values. No desktop or user configuration is accessed.

## Open issues

App wiring, persistence-outcome classification and independent QA/architect review
remain open. The orchestrator owns shared board/index/status updates. No new ADR,
commit or merge was made; this is a bounded Core implementation handoff.

## Handoff core-engineer -> orchestrator / qa

Done: scheduler, six requested regressions, three negative/boundary tests and crate
format/Clippy checks. Verify with the test/format/Clippy commands above. Review the
public callback protocol, retry timestamp anchor and persistence-result mapping
before App integration. App must restore desktop first; this module performs no I/O
or waiting. Native recovery, full integration, coverage and mutation testing remain
separate work. Only the owned module and this record were edited.
