# R0-07 window generation bridge

Date: 2026-12-09
Role: ui-engineer
Scope: `crates/drape-app/src/window_generation.rs`; synthetic in-memory portion of spec case `R07-window-recreate-and-stale-completion`.

## What changed

Implemented the in-memory bridge with `WindowGenerations`, copyable `WindowTicket { window, generation }`, and `GenerationExhausted`. Each registration replaces the previous instance. Retirement preserves generation history while invalidating tickets. Checked increment invalidates the last ticket on overflow and permanently rejects further registration for that ID; other IDs remain usable. No native handles, unsafe, I/O, desktop operations or user configuration were added. The requested non-test dead-code allowance names R0-07 dispatch wiring.

## Named tests and commands

Tests written:

- `window_recreate_rejects_stale_completion`
- `retired_window_rejects_all_tickets`
- `unknown_window_ticket_is_rejected`
- `generation_overflow_fails_closed`
- `registration_replaces_even_an_active_generation`
- `retiring_one_window_preserves_another`

Commands run from the worktree root in PowerShell use this toolchain setup (paths here are repository placeholders):

```powershell
$env:CARGO_HOME='<repo>/.tools/cargo'; $env:RUSTUP_HOME='<repo>/.tools/rustup'; $env:PATH="$env:CARGO_HOME/bin;$env:PATH"; cmd /c "scripts\cargo-windows.cmd test -p drape-app --locked window_generation"
```

RED observed before production implementation: targeted test command exited 1 with missing new API types (`WindowGenerations`, `WindowTicket`, `WindowState`, `GenerationExhausted`). This is the expected new-API compile failure.

Additional exact commands run with the same toolchain setup:

```powershell
$env:CARGO_HOME='<repo>/.tools/cargo'; $env:RUSTUP_HOME='<repo>/.tools/rustup'; $env:PATH="$env:CARGO_HOME/bin;$env:PATH"; cmd /c "scripts\cargo-windows.cmd test -p drape-app --locked"
$env:CARGO_HOME='<repo>/.tools/cargo'; $env:RUSTUP_HOME='<repo>/.tools/rustup'; $env:PATH="$env:CARGO_HOME/bin;$env:PATH"; cmd /c "scripts\cargo-windows.cmd fmt -p drape-app -- --check"
$env:CARGO_HOME='<repo>/.tools/cargo'; $env:RUSTUP_HOME='<repo>/.tools/rustup'; $env:PATH="$env:CARGO_HOME/bin;$env:PATH"; cmd /c "scripts\cargo-windows.cmd clippy -p drape-app --all-targets --locked -- -D warnings"
```

- Full crate test command exited 0: nine unit tests (all six new tests above plus three CLI routing tests) and two CLI integration tests passed, 11 total, zero failed. The existing integration test `restore_reports_unavailable_without_starting_ui` checks the unavailable recovery path; no real desktop mutation was reported. Cargo warned that incremental-cache hard links failed and it copied files instead.
- First formatting check exited 1: one generation-assignment line needed collapsing. Applied that whitespace-only correction and reran the exact formatting command above: exit 0, no formatting differences.
- Clippy exited 0 with `-D warnings` before the whitespace-only correction.
- All wrapper commands printed `'vswhere.exe' is not recognized as an internal or external command` but continued successfully into Cargo.

## What was NOT tested

Native Slint window creation/destruction, event-loop dispatch, borrowed HWND detach, COM/OLE revocation, renderer/effect/icon adapters, UIA/Narrator, desktop safety recovery, OS build/DPI/monitor matrix and resource profiles. Unit tests only exercise synthetic in-memory state; no interactive Windows evidence is claimed.

## Open issues

App dispatch wiring is outside this owned module; R0-07 integration must keep one registry alive across close/recreate, retire before destruction, and check tickets on the event loop immediately before applying results. Retired ID history intentionally remains allocated while old completions can arrive; integration must manage registry lifetime without resetting generations with tickets in flight. Native resource detach/revoke ordering requires separate shell/QA evidence.

## Handoff ui-engineer -> orchestrator / qa

- Context: bounded generation bridge slice of the owner-authorised R0-07 work.
- Done: bridge and six tests implemented; RED observed, full crate tests, final formatting check and Clippy passed.
- Not done: independent QA and main/event-loop/native integration. Full R0-07 acceptance remains pending.
- Contract: `register(u64) -> Result<WindowTicket, GenerationExhausted>`, `retire(u64)`, `accept(WindowTicket) -> bool`; no Core or native interface change.
- Verify: use the shared toolchain setup above and the crate-only locked test/format/Clippy commands requested by the task.
- Risks: this slice cannot establish native lifetime correctness; task status/index/shared records remain with the orchestrator.
