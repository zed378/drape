# Resumed recovery and publication continuation QA

Date: 2026-11-27. Sole sequential QA session, capped at 20 assistant turns.
Existing dirty work is preserved. No native desktop, Explorer, registry or
user-config operation; no commit, merge or DONE is implied.

## Queue

Read CLAUDE.md, testing strategy, prior Nov27 QA checkpoint, Windows Cargo
wrapper and Rust CI/boundary runner. Await authors tests-only RED requests and
source freeze. Then run focused checks and required sequential locked gates;
record named evidence and limits before handoff.

The previous queue passed a Release build but stopped on a recovery.rs formatting
difference; none of its unrun integrated checks is treated as acceptance here.

Verification plan: locked workspace Release build, format check,
denied-warning Clippy with CARGO_INCREMENTAL=0, workspace tests,
architecture boundaries with repository-local Cargo/Rustup environment,
then Core llvm-cov summary with fail-under-lines 80. All execution is
sequential and final gates await both source freezes.

## Tests-first behavioral RED

Both tests compiled and ran against their tests-only source before each author
was released to implement. Commands executed sequentially using the Windows
Cargo wrapper; both exited 101 with failed assertions, not compilation errors.

- `test -p drape-core --locked terminal_cleanup_retry_mediates_fresh_live_or_uncertain_owner`:
  failed at recovery.rs:605 for Other(11), actual AcquireSnapshot versus expected
  RequestOwnerRestore. Full log: `%TEMP%/drape-resumed-recovery-red.log`.
- `test -p drape-shell-windows --locked before_mutation_requires_operation_specific_unchanged_bindings`:
  failed at config_publication.rs:1587, actual NotCommitted versus expected
  Indeterminate. Full log: `%TEMP%/drape-resumed-publication-red.log`.

Recovery author has since frozen the corrected source and explicitly hands
scoped formatting to QA if needed. Publication author was notified of RED and
may implement its approved narrow proof tightening. No GREEN, mutation or
integrated verification has run in this session.

## Handoff at 20-turn session ceiling

This session ends at 20 assistant turns. A fresh sole QA session must wait for
publication freeze, run the new focused tests and complete recovery/publication
suites, then meaningful behavioral mutations with exact-byte backup/hash
restoration, followed by sequential locked Release/format/Clippy/workspace,
architecture boundaries and Core coverage. No verification process is running;
the RED orchestration process finished exit 0 after recording the two expected
child-command failures. The earlier idle timer has no verification or mutation
effects. Source edits remain owned by their authors.

The recovery suggested mutation moves terminal_safe cleanup back before the
live-owner match. Publication suggested mutation should remove its new
operation-specific unchanged-binding prerequisite. Coordinate freeze before
either mutation and restore in finally with matching full-file SHA-256.

No native identity/confinement/durability, Guard IPC, App composition,
process-death recovery, Windows 10/11 VM, DPI or monitor acceptance is proved.
Both tasks remain WIP and no acceptance item is waived.
