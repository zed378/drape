# R0-05 duplicate restore coordination follow-up

Date: 2026-11-26. Role: core-engineer, continuing `recovery_prototype` by
orchestrator handoff. Status: partial implementation, awaiting independent QA;
no commit, merge or full R0-05 acceptance.

## Scope and authority

The owner requested parallel continuation with at most 20 turns per agent
session. The architect approved this narrow correction under
[ADR-033](../DECISIONS.md), without changing any production port, format or
capability. Graph discovery tools were unavailable; scoped local reads were used.

References: [recovery specification](../specs/R0-05-native-icon-recovery.md),
especially dispatch rule 4; [initial prototype record](./2026-11-26-R0-05-pure-prototype.md);
[prior QA evidence](./2026-11-26-parallel-continuation-qa.md);
[architecture](../../docs/ARCHITECTURE/00-SYSTEM-ARCHITECTURE.md);
[migration](../../docs/ARCHITECTURE/03-RUST-MIGRATION.md);
[Windows integration](../../docs/PLATFORM/00-WINDOWS-INTEGRATION.md);
[security](../../docs/SECURITY/00-SECURITY-AND-PRIVACY.md);
[coding standards](../../docs/ENGINEERING/00-CODING-STANDARDS.md); and
[testing strategy](../../docs/TESTING/00-TESTING-STRATEGY.md).

## Finding and change

`crates/drape-core/src/recovery.rs` previously treated a duplicate `Restore`
during `WriteRestorePending` as an interruption requiring `FenceSnapshot`.
This displaced the original correlated write, making its later definite failure
unobservable to the caller. A duplicate after the settled `ReadyForRecovery`
handoff also issued another suspension write.

The `Restore` dispatch now preserves those two states unchanged. Other states
retain their previous interruption behavior. Host loss, authority loss and
external-change events still fence an outstanding suspension write; stale write
replies cannot consume the new fence. A definitively failed suspension write
still permits a later restore retry from `Suspended`.

This prototype ends at the recovery handoff. It has no explicit retry episodes,
request IDs, waiter registry, completed downstream recovery or rearm. Therefore
the idempotent handoff state does not implement classification of a later genuine
explicit recovery episode. That remains part of the full recovery machine and
must not be inferred from repeated unqualified `Event::Restore` inputs here.

## Tests-first evidence and verification handoff

The four regression/contrast tests were added before the implementation change.
The sole QA runner confirmed behavioral RED for
`scripts/cargo-windows.cmd test -p drape-core --locked recovery::tests`:
13 passed and exactly these three failed:

- `duplicate_restore_preserves_pending_suspension_write`: an unexpected fence
  replaced the pending write.
- `duplicate_restore_preserves_ready_recovery_handoff`: an extra suspension
  write appeared after the completed handoff.
- `duplicate_restore_keeps_matching_write_failure_observable`: the original
  write failure was ignored as stale after the duplicate changed its effect ID.

The fourth test,
`recovery_losses_still_fence_pending_suspension_write`, passed in that RED run.
The implementation author did not execute tests, builds or formatting commands,
following ADR-029's sole sequential QA queue.

The implementation is frozen for QA, including pinned scoped rustfmt. Requested
checks: the focused recovery suite, locked workspace build/format/Clippy/tests,
Core coverage and boundary tests. A meaningful mutation removes the duplicate
`Restore` guard and must fail the three named regression tests above. QA should
restore exact source bytes before final gates. Final command results belong in
the continuation QA record; no passing post-change result is claimed here.

## Not tested and not determined

No native API, visibility change, actual desktop restoration, App/Guard wiring,
Windows build/DPI/monitor matrix, process death, authenticated IPC, filesystem
durability or recovery-state parsing result is established by this slice. No
production icon mutation or capability is enabled. The full draft recovery
specification remains unaccepted and its complete acceptance matrix remains open.

## Handoff core-engineer to QA and orchestrator

- Done: tests-first duplicate-restore regression coverage and narrow dispatch fix.
- Not done: complete recovery machine and native acceptance.
- Contract/interface changed: none; existing experimental events/states retained.
- How to verify: focused command and mutation above, then the sole QA gate queue.
- Risks: downstream integration must distinguish attached duplicate requests from
  later authenticated explicit recovery episodes.
