# Codex parallel continuation (e00)

Date: 2026-12-09. Role: orchestrator/architect. The owner asked for continued
parallel implementation with the orchestrator dispatching the locally installed
Codex CLI, at most 20 turns per agent session.

## Base

The 2026-11-30 continuation existed only as uncommitted work in the main
checkout. It was captured unchanged as snapshot commit `425be03` on
`claude/project-thread-macres` (excluding `.tmp/`) without modifying the main
checkout's working tree, index or branch. All workstreams start from it.
`origin/main` does not contain R0-05/R0-06/R1-02 work, so it was not used as
the base.

## Turn limit mechanism

Codex CLI 0.174.0 `exec` has no max-turns option. Each session ran through a
wrapper that reads the `--json` event stream and terminates the session when a
21st tool action (shell command, file change, MCP or web call) starts, plus a
50-minute wall-clock timeout. The prompt stated the same 20-action budget.
Sessions ran with `-s workspace-write -C <worktree>`; no bypass or full-access
flag was used, and escalation requests were rejected by non-interactive mode.
Actions used: R0-05 15, R0-06 14, R1-02 17. None reached the cap.

## Workstreams (WIP stays at the existing three tasks)

| Task | Branch | Record | Result |
|---|---|---|---|
| R0-05 | `claude/R0-05-recovery-gap` | [protocol gap](./2026-12-09-R0-05-protocol-gap.md) | Added `replayed_disarm_acknowledgement_never_completes_pending_release`; passed on existing code (coverage, not a bug fix). |
| R0-06 | `claude/R0-06-icon-pixels` | [icon pixels](./2026-12-09-R0-06-icon-pixels.md) | New pure `icon_pixels` module: bottom-up DIB to top-down packed Bgra8 straight alpha for an explicit `DibAlpha`; six named tests; not wired into the worker. |
| R1-02 | `claude/R1-02-fixtures` | [fixture gap](./2026-12-09-R1-02-fixture-gap.md) | Real defect: duplicate memberships whose `missingSince` differs below millisecond precision loaded writable. Fixed in `config/read.rs`; RED then GREEN; two hand-written fixtures, four named tests. |

File ownership was disjoint. Codex wrote only its own source files and record;
the orchestrator owns this record and the shared board, index and changelog.

## Orchestrator review

- R0-05: test-only diff; verified it exercises accepted-reply replay rather
  than the existing unknown-ID case.
- R0-06: no unsafe, checked arithmetic and `try_reserve_exact` before
  allocation. Note: a non-Windows copy of `ShellIconDib` exists so the module
  compiles off Windows; it duplicates the Windows struct's fields and must stay
  in sync. `classify_alpha` is a heuristic only; native pixel semantics remain
  unverified.
- R1-02: the fix keys the precision comparison by field name so `addedAt` and
  `missingSince` cannot collide; no interface or schema change.
- Personal absolute paths in Codex-written records were replaced with `<repo>/`.

## Verification (integration branch, merged result)

Run by the orchestrator through `scripts/cargo-windows.cmd` with the repository
local toolchain:

- `cargo fmt --all -- --check`: exit 0.
- `cargo clippy --workspace --all-targets --locked -- -D warnings`: exit 0.
- `cargo test --workspace --locked`: exit 0; 310 tests passed, 0 failed
  (default features; 53 Core unit, 128 shell, 46 infrastructure config-store).
- `python scripts/check-rust-boundaries.py`: 8 boundary tests pass.

Not run: Release build, recovery-feature shell tests, coverage, mutation
testing, documentation link check. Not tested at all: native recovery, Guard,
IPC, real desktop icons, native pixel output, OneDrive/provider behaviour,
native filesystem publication, Windows 10/11 build/DPI/monitor matrix.
No desktop mutation, Explorer control, registry change or real user config was
used. No task becomes DONE; independent different-role review is pending.

## Follow-up: Rust Windows CI boundary check (2026-12-09)

The hosted `Rust Windows x64 gates` job failed in `scripts/check-rust-boundaries.py` on this branch and on `main` alike: `cargo metadata --offline --locked` exited 101 because the Windows build only downloads Windows-target crates, while metadata resolves every target. The mutation tests also used `cargo generate-lockfile --offline`, which re-resolves every package from the local index cache and fails when that cache lacks newer versions.

Fix: the workflow runs `cargo fetch --locked` before the boundary check, and mutation graphs use `cargo metadata --offline` without `--locked` on the copied lockfile, so only the injected edge (already locked) is added. Reproduced on Linux with a fresh `CARGO_HOME`: metadata failed with 101 before the fetch and succeeded after; all 8 boundary tests then passed. Hosted Windows rerun pending at the time of writing.

## Follow-up: dependency advisories (2026-12-09)

After the boundary fix, the hosted job passed all 8 boundary tests and then failed `cargo deny` on new advisories against `serde_json` 1.0.154 (RUSTSEC-2026-0649, -0650 patched in 1.0.157; RUSTSEC-2026-0659 patched in 1.0.156) and a yanked `pin-project-lite` 0.2.18 (via Slint's `tracing`). The workspace pin moves to `serde_json` =1.0.157 and the lock to `pin-project-lite` 0.2.19; no advisory is suppressed. ADR text naming 1.0.154 stays as the dated decision. On Linux: fmt and denied-warning Clippy pass, 266 workspace tests pass with 0 failures (Windows-only tests not run there). `cargo deny` itself was not run locally; the hosted Windows rerun is the evidence.
