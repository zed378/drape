# R0-05 recovery acquisition fix: final QA checkpoint

Date: 2026-11-30. Role: sole QA. Session ceiling: 20 assistant turns. Source
and tests were not edited by QA; the only source writes were the scoped
behavioral mutation and exact-byte restoration. Validation was sequential.
No native desktop, Guard, user configuration, commit, merge or push was used.

## Focused evidence

The complete `recovery::tests` module passed: **35 passed, 0 failed**.
`recovery::tests::acquisition_retains_succession_evidence_until_fence` then
passed as a focused GREEN.

The mutation replaced the settled-snapshot acquisition-owner match condition
with `if false`. The named regression rejected the mutation at its intended
assertion, `authenticated succession evidence during acquisition must route to
fencing` (exit 101; 0 passed, 1 failed). The mutation log contains two
`unused_variables` warnings caused by the deliberate test mutation; the failure
was the expected behavioral assertion, not compilation or setup.

Exact source restoration was verified using the full-file SHA-256:

| Checkpoint | SHA-256 |
|---|---|
| Before mutation | `ee0ea4f53b497ed313af6a5f9463df8ee1e9c81cbcb8fcfc61854a19fca925a9` |
| Backup | `ee0ea4f53b497ed313af6a5f9463df8ee1e9c81cbcb8fcfc61854a19fca925a9` |
| Restored source | `ee0ea4f53b497ed313af6a5f9463df8ee1e9c81cbcb8fcfc61854a19fca925a9` |

Commands were run via `scripts/cargo-windows.cmd` with locked dependencies and
`CARGO_INCREMENTAL=0`; the complete command, duration, test-result lines and
logs are persisted in `.tmp/a16-qa/results.json` and the adjacent logs.

## Integrated gate checkpoint

`cargo build --workspace --release --locked` passed in 59.67 seconds.
`cargo fmt --all -- --check` failed because rustfmt requests line wrapping in
the two `AcquireSnapshot` pending checks in `crates/drape-core/src/recovery.rs`
(around lines 2643 and 2661). This is a mechanical source-formatting repair;
QA stopped at the first failed gate and did not edit production source.

Clippy, workspace tests, `drape-shell-windows --features recovery`, Rust
architecture boundaries and Core line coverage were not run after the format
failure. They remain pending a source-owner formatting handoff and a fresh
serial QA session. The native protocol, Guard/IPC, forced-kill paths, Windows
10/11 matrix, and full R0-05 acceptance are not established by this checkpoint.

## Handoff

- Done: 35 focused recovery tests, named regression GREEN, matching-branch
  mutation rejected at the intended assertion, exact source restoration, and
  locked Release build.
- Not done: format repair and all later integrated gates listed above.
- How to verify next: source owner runs `rtk cargo fmt --all -- --check` after
  applying formatting, then sole QA repeats the serial queue.
- Status: no task completion, merge or DONE claim.
