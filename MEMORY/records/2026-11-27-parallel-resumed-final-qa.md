# Resumed parallel implementation final QA

Date: 2026-11-27. Sole sequential QA continuation after the prior session
reached its 20-turn ceiling. Both authors froze source before this queue.
Existing dirty work is preserved; no commit, merge or DONE is implied.

## Tests-first and focused evidence

The [prior QA checkpoint](./2026-11-27-parallel-resumed-qa.md) records both
compiled behavioral RED assertions before production edits. This fresh session
ran the new tests and complete affected suites sequentially, all exit 0:

- `terminal_cleanup_retry_mediates_fresh_live_or_uncertain_owner`: 1 passed.
- `before_mutation_requires_operation_specific_unchanged_bindings`: 1 passed.
- `test -p drape-core --locked recovery::`: 42 passed.
- `test -p drape-shell-windows --locked config_publication::tests`: 38 passed.

All Cargo commands use `rtk proxy scripts/cargo-windows.cmd`. The initial format
check found three new assertion wrapping differences in the publication test;
QA applied the authors' scoped formatting handoff with `fmt -p drape-shell-windows`.
No behavioral correction was required by QA.

## Behavioral mutations and exact restoration

Each complete source file was backed up in TEMP before mutation and restored
inside `finally`. Before, backup and restored SHA-256 values matched. Both
mutations failed the respective new regression with exit 101 and failed
assertions; compilation succeeded.

| Mutation | Rejected test | Source SHA-256 before = backup = restored |
|---|---|---|
| Move retained Safe cleanup above owner classification | `terminal_cleanup_retry_mediates_fresh_live_or_uncertain_owner` | `bb873eb5a9abaa592327638b1aa8dde0483c73402d70b05dcc8dbbe0335edefc` |
| Remove operation-specific unchanged-binding gate | `before_mutation_requires_operation_specific_unchanged_bindings` | `c036cda13352f0572ac026488a2a3429116a5a58a0f56763a8666c3a64fe3e6b` |

Full logs use `%TEMP%/drape-resumed-final-*.log`; hash-named source backups and
`drape-resumed-final-mutations.json` are retained beside them.

## Integrated queue

Locked Release build passed (57.51 seconds); format check passed; denied-warning
Clippy with CARGO_INCREMENTAL=0 passed without warnings (8.00 seconds);
`test --workspace --locked` passed 270 named tests, zero failed. Full logs and
`drape-resumed-final-gates.json` are retained in TEMP. The next sequential queue
is architecture boundaries, Core llvm-cov with fail-under-lines 80, and complete
Core source report validation. These final checks remain pending in this live
checkpoint. No verification gate overlaps another.

## Limits

These checks exercise pure recovery policy and shell-local publication evidence.
They establish no native principal/process identity, authenticated IPC, Guard
readiness or actual restoration, filesystem confinement/durability, App/Guard
composition, forced-kill recovery or Windows 10/11 VM/DPI/monitor behavior.
No desktop visibility, Explorer, registry or user-config operation occurred.
R0-05 and R1-02 remain WIP; no acceptance requirement is waived.

## Session handoff checkpoint

At assistant/tool turn 18 of the 20-turn session ceiling, the only active
verification process is the sequential final runner, session 54288 in this
agent session. It is running architecture boundaries followed by Core coverage
and its full-source report check. Root cannot assume this process handle is
available in another session; persisted progress is
%TEMP%/drape-resumed-final-extra-gates.json and the three corresponding logs.
If all finish successfully, append their exact results to this record.
All earlier focused, mutation, Release, format, Clippy and 270 workspace-test
evidence above is complete. Source is restored and frozen.

## Last observed final queue results

- boundaries: exit 0; log `%TEMP%/drape-resumed-final-boundaries.log`.
- coverage: exit 0; log `%TEMP%/drape-resumed-final-coverage.log`.
- coverage-check: exit 0; log `%TEMP%/drape-resumed-final-coverage-check.log`.

Core line coverage 95.06172839506173%; region coverage 93.23618366785813%. Complete Core source inclusion checker passed. Architecture runner reports 8 tests passed. All requested sequential gates completed.
