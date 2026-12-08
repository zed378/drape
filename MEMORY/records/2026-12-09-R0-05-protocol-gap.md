# R0-05 replayed cleanup acknowledgement coverage

Date: 2026-12-09
Role: core-engineer
Scope: one pure Core recovery regression in `crates/drape-core/src/recovery.rs`.

## Required case and coverage comparison

The R0-05 task card requires rejection of stale/replayed acknowledgements.
The recovery spec's Effects section says stale replies never consume the
pending effect; dispatch rule 1 rejects replay, and invariant 20 requires no
effects from stale replies. Terminal Safe cleanup requires matching disarm
and then matching authority release before completion.

Existing `stale_replies_and_duplicate_restore_preserve_pending_effect` checks
an unknown reply ID (999), not replay of an acknowledgement already accepted
by the machine. `safe_disarm_precedes_release_and_rearm_stays_disabled` checks
cleanup order, but does not replay its accepted disarm acknowledgement.
The coordination transition matrix checks determinism and selected safety
invariants, not this specific accepted-reply replay sequence.

Other required areas already have named subset coverage, including
`owner_death_during_live_request_recovery`,
`rejected_record_identity_precedes_live_owner_control`, and
`rejected_record_write_prohibition_all_events`. Authentication, role validation,
generation validation, full Guard-death/hide behavior and byte parsing are
outside the exposed coordination subset; no new protocol API was invented.

## What changed

Added `replayed_disarm_acknowledgement_never_completes_pending_release`.
It acquires a synthetic Safe snapshot, accepts the matching disarm reply,
then replays that exact accepted reply three times during pending release.
Each replay must return no effect/result and preserve the entire machine.
Only the matching release acknowledgement completes cleanup and clears
authority. Replaying either accepted cleanup acknowledgement after completion
must also leave state unchanged and produce no duplicate completion.

The regression was written before any production change and passed on its
first executable run. This is added coverage, not a reproduced bug or a
RED/GREEN fix. Production code and protocol semantics were unchanged.
Removing pending-reply ID correlation would make the replay prematurely
complete release and fail this test; no mutation run was performed.

## Commands and observed results

Initial command:

```powershell
rtk proxy cargo test -p drape-core --locked replayed_disarm_acknowledgement_never_completes_pending_release
```

Exit 1: Cargo was absent from PATH; no test ran. This was a tool-resolution
failure, not behavioral RED or a sandbox rejection.

The installed repository-local toolchain was located in the main checkout.
Every successful Cargo command below used this process-local setup:

```powershell
$env:CARGO_HOME = '<repo>/.tools/cargo'; $env:RUSTUP_HOME = '<repo>/.tools/rustup'; $env:PATH = '<repo>/.tools/cargo/bin;' + $env:PATH
```

Exact command suffixes and results:

- `rtk proxy scripts/cargo-windows.cmd test -p drape-core --locked replayed_disarm_acknowledgement_never_completes_pending_release`: exit 0; 1 named regression passed, 52 unit tests filtered out; integration tests filtered out.
- `rtk proxy scripts/cargo-windows.cmd test -p drape-core --locked recovery`: exit 0; 52 recovery tests passed, 1 other unit test filtered out; integration tests filtered out.
- `rtk proxy cargo fmt -p drape-core -- --check`: exit 0, no output; no formatting edit required.
- `rtk proxy scripts/cargo-windows.cmd test -p drape-core --locked`: exit 0; 53 unit tests, 10 config-store tests, 16 domain tests and 14 layout tests passed (93 total); 0 doc-tests.
- `rtk proxy git diff --check`: exit 0, no output before this record was added.
- `rtk proxy git diff --stat`, `rtk proxy git diff -- crates/drape-core/src/recovery.rs`, `rtk proxy git status --short`: only the 52-line test addition was present before this record.

The Windows wrapper printed `'vswhere.exe' is not recognized as an internal
or external command` on each test invocation, but compilation/execution
continued and each test command exited 0. No build tooling was edited.
Code graph tools were unavailable; bounded local reads were used instead.

## What was NOT tested

No native calls, actual desktop visibility, Explorer control, registry or
system changes, real recovery/config files or personal data were exercised.
All new regression input is synthetic in-memory data. No native IPC
authentication, Guard death, forced-kill, reboot, Windows build/DPI/monitor
matrix, byte parser, mutation testing, coverage measurement, other-crate tests,
release build or Clippy was run. Passing Core tests establishes only the
prototype behavior, not native recovery or full R0-05 acceptance.

## Open issues

No spec ambiguity was found for the selected replay case. Full draft-6/spec
acceptance, native evidence, production adapters and the wrapper diagnostic
remain outside this change. R0-05 is not marked DONE.

## Handoff core-engineer -> orchestrator / qa

- Done: one direct replay regression and crate-scoped verification; no production fix needed.
- Review: confirm the replay cannot consume pending release or duplicate completion.
- Verify: use the toolchain setup and exact locked commands above.
- Not done: independent QA review, full protocol implementation and native acceptance.
- Contract/interface changed: none; test and this owned record only.
- Orchestrator owns any task-board/index updates; no shared files were edited.
- No commit, push, branch or worktree operation was performed.
