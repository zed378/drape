# Parallel continuation QA

Date: 2026-11-27. Sole sequential QA queue for the owner's parallel continuation;
each agent session is capped at 20 assistant turns. The inherited dirty work is
preserved. No commit, merge or DONE is implied.

## Queue and current evidence

Read CLAUDE.md, the testing strategy, and the preceding resumed QA records.
Implementation owners retain their disjoint sources. Await tests-only behavioral
RED requests, then both production source freezes before focused GREEN,
meaningful mutations with exact-byte restoration, and the integrated locked
Release/format/Clippy/workspace/boundary/Core-coverage queue.

## Tests-first checkpoint and session handoff

Both tests compiled before production edits and failed at intended assertions:

- `newly_observed_safe_survives_owner_mediation_and_record_regression` failed
  at recovery.rs:656 for Other(11)/Normal/Done: actual WriteRestorePending,
  expected DisarmGuard. Log: `%TEMP%/drape-next-recovery-red.log`.
  The child Cargo summary is 0 passed/1 failed. The initial nested PowerShell
  command incorrectly expanded its exit-code variable in the outer shell, so
  its outer exit 0 is not child success; behavioral RED comes from the compiled
  assertion and failed Cargo summary. Subsequent commands use single quoting.
- `temporary_registry_cleanup_preserves_namespace_and_owned_identity` failed
  at config_publication.rs:826: actual Some(Temporary(InvalidState)), expected
  Some(InvalidToken), against the rejecting new-API stub. Log:
  `%TEMP%/drape-next-publication-red.log`. Outer RTK exit 1; Cargo failed summary
  0 passed/1 failed. The placeholder produced its expected dead-code warning.

The negative recovery test
`unaccepted_safe_snapshot_never_establishes_terminal_cleanup` passed before
production edits: 1 passed, exit 0. Log:
`%TEMP%/drape-next-recovery-negative.log`.

Authors were notified of RED and released to implement their approved scopes.
This QA session hands off within the 20-assistant-turn ceiling; no verification
process remains active. A fresh sole QA session must wait for BOTH freezes,
run the new tests/full affected suites, meaningful agreed mutations with exact
byte/hash restoration, then sequential locked Release, format, denied-warning
Clippy, workspace tests, architecture boundaries and Core llvm-cov >=80% with
complete-source report validation. All Cargo commands use
`rtk proxy scripts/cargo-windows.cmd`. The boundary runner is
`scripts/check-rust-boundaries.py`, requiring repo-local Cargo/Rustup environment.
Coverage uses `llvm-cov --package drape-core --locked --json --output-path
coverage/core.json --fail-under-lines 80`, then
`scripts/ci/check-core-coverage.py coverage/core.json`.

No GREEN, mutation or integrated gate has run in this session. No desktop,
Explorer, registry or user-config action is included. Native identity, IPC,
Guard recovery, filesystem durability/confinement, App integration and the
Windows 10/11 DPI/monitor matrix remain outside these pure-policy checks.
