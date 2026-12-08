# Codex next round (e10)

Date: 2026-12-09. Role: orchestrator/architect. The owner asked to commit the
e00 round to main and continue. Main was fast-forwarded to `139c022` (e00 round
plus R0-03 CI and advisory fixes). This round starts from that commit.

## Local cleanup

The main checkout's working tree was compared with snapshot `425be03` by
building a tree from a temporary index (excluding `.tmp/`): identical
(`399086f`). It was stashed with untracked files as
`pre-main-ff backup 2026-12-09` (not dropped), `main` was fast-forwarded to
`origin/main`, and the e00 worktrees were removed after confirming their
branches are ancestors of `origin/main`.

## Board

R1-02 moved from WIP to REVIEW (partial): its e00 slice is verified and no
writer is active. R0-08 moved from REVIEW (partial) back to WIP for this
round. WIP stays at three: R0-05, R0-06, R0-08. R0-07, R0-09, R1-04, R1-05
remain dependency-blocked; R0-10 and R1-06 remain BLOCKED.

## Method

As in [e00](./2026-12-09-e00-codex-parallel-continuation.md): one worktree and
`claude/<task>-<slug>` branch per workstream from `origin/main`, one
`codex exec -s workspace-write` session each through the wrapper that stops a
session when a 21st tool action starts. Actions used: R0-05 17, R0-06 18,
R0-08 14.

The Codex sandbox has no network, and main's updated `serde_json` 1.0.157 and
`pin-project-lite` 0.2.19 were not in the local cache, so no Codex session
could compile. The orchestrator ran `cargo fetch --locked` and then verified
each workstream itself (see each record's "Orchestrator verification").
Future rounds should fetch before dispatch.

## Workstreams

| Task | Branch | Result |
|---|---|---|
| R0-05 | `claude/R0-05-guard-loss` | `host_loss_suspension_survives_restore_and_restart`; passed on existing code (coverage). Guard-specific events are not in the prototype's exposed event set; recorded as a gap, no API invented. |
| R0-06 | `claude/R0-06-owned-pixels` | `ShellIconResponse::into_icon_bitmap(DibAlpha)` consumes the DIB, uses the request byte limit and rejects size mismatches; three named tests. Orchestrator corrected the module doc comment. |
| R0-08 | `claude/R0-08-hook-gap` | Defect: a disabled callback read the deferred message before admission refused it. Fixed by checking `accepting` first. Orchestrator confirmed RED by reverting only the production hunk (1 failed at `!read.get()`), then GREEN after exact restoration. |

## Verification (integration branch `claude/next-round-20261209`)

Through `scripts/cargo-windows.cmd` with the repository local toolchain:
`cargo fmt --all -- --check` exit 0; `cargo clippy --workspace --all-targets
--locked -- -D warnings` exit 0; `cargo test --workspace --locked` exit 0,
315 passed, 0 failed; `python scripts/check-rust-boundaries.py` 8 passed.

Not run: Release build, recovery-feature tests, coverage, mutation testing
beyond the R0-08 RED check, documentation link check. Not tested: real hook
installation, native icon pixels, Guard/IPC, desktop icon state, Windows 10/11
matrix. No desktop mutation, Explorer control, registry change or real user
config was used. No task is DONE; independent review pending.
