# Interrupted coordinated recovery/publication QA checkpoint

Date: 2026-11-26. Role: QA (`qa_continue`). Maximum 20 assistant turns per session. Sole sequential queue; no native/Desktop/Explorer/user-configuration operations or commit.

## Tests-first RED

`rtk proxy scripts/cargo-windows.cmd test -p drape-core --locked restore_retry_` exited 1 with three behavioral failures: `restore_retry_reacquires_before_using_retained_authority`, `restore_retry_uses_fresh_owner_and_authority_classification`, and `restore_retry_cannot_replenish_exhausted_acquisition_allowance`. The first two observed `WriteRestorePending` instead of `AcquireSnapshot`; the third observed a write despite exhausted acquisition allowance. The separately corrected `duplicate_restore_keeps_matching_write_failure_observable` also failed behaviorally (exit 1, direct write versus acquisition).

`rtk proxy scripts/cargo-windows.cmd test -p drape-shell-windows --locked temporary_registry_publication_` exited 1 with 15 E0061 errors because the observed-byte argument was absent from the production signature. This is compile RED; no assertions executed.

## Initial GREEN and review interruption

Scoped pinned rustfmt succeeded for only `recovery.rs` and `config_publication.rs`. Recovery focused GREEN: 37 passed. Publication focused GREEN: 33 passed. These results precede the recovery architect correction: the broad retry-acquisition branch incorrectly changed HostLost and ExternalChange specialized routes. Root rejected that broad scope; its passing tests do not establish corrected recovery acceptance.

The persisted queue was interrupted by Ctrl+C on root's instruction while starting the recovery mutation. Abrupt interruption left the mutation in source; the author detected the missing branch and made no corrective write. QA restored the exact removed block at the unique whitespace-only marker left by its regex replacement and confirmed the publication observed-byte guard remains present. No pre-mutation hash was persisted before interruption, so byte-exact restoration is NOT certified. The restored source is the pre-review broad branch, still requiring the author's narrower explicit-Restore correction. Source ownership returns to the author/root after this checkpoint.

No mutation result, final Release/format/Clippy/workspace/boundary/coverage acceptance is claimed. A fresh sole QA session must verify corrected source, run behavioral mutations with persisted backups BEFORE mutation, then finish all final gates. Do not reuse the 37-test pre-correction GREEN as final evidence.

## Queue handoff

Logs/results: `%TEMP%/drape-coordinated-publication-qa-e3bo1jtu`. `results.json` records scoped format, recovery GREEN and publication GREEN only. The interrupted Python runner was inline in the tool call, not saved. Environment: repository-local `.tools/cargo` and `.tools/rustup`, `.tools/cargo/bin` prepended to PATH, `CARGO_INCREMENTAL=0`. Commands use `rtk proxy scripts/cargo-windows.cmd`; boundaries use `rtk proxy python scripts/check-rust-boundaries.py` under that PATH. Final workspace gates, coverage, local record links and scoped whitespace remain pending. Existing dirty changes are retained.
