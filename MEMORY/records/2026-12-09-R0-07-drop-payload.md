# R0-07 extracted drop payload validator

Date: 2026-12-09
Role: shell-engineer-windows
Scope: portable validation in `crates/drape-shell-windows/src/drop_payload.rs` only; OLE extraction and application wiring are excluded.

## Checkpoint

Five regression tests have been written before production implementation:

- `invalid_and_oversize_drop_payloads_are_rejected_before_allocation`
- `unsupported_and_virtual_formats_fail_closed`
- `move_effect_is_downgraded_to_reference_only`
- `stale_generation_drop_is_rejected`
- `valid_file_list_yields_reference_items_in_order`

The allocation-boundary test uses a materialization callback counter, without a global allocator or unsafe code. All payloads are synthetic UTF-16 buffers in memory.

## Commands and results

All Cargo commands run from the worktree root with this PowerShell setup (the shared toolchain belongs to the main repository):

```powershell
$env:CARGO_HOME='<repo>/.tools/cargo'; $env:RUSTUP_HOME='<repo>/.tools/rustup'; $env:PATH="$env:CARGO_HOME/bin;$env:PATH"
```

- `cmd /c "scripts\cargo-windows.cmd test -p drape-shell-windows --locked drop_payload"`: started for RED; still running at this checkpoint. Output includes `'vswhere.exe' is not recognized as an internal or external command, operable program or batch file.` No RED or GREEN result claimed yet.

## Not tested

Native OLE, clipboard, COM registration, actual files, desktop integration, Windows build/DPI/monitor matrix, UIA and Slint integration are outside this pure validator scope and were not exercised. No desktop icons, Explorer, registry, system settings or real user configuration were accessed.

## Open issues

Wrapper test completion and subsequent implementation/verification remain pending at this checkpoint. Graph discovery tools were unavailable; localized repository reads were used. Owner acceptance dated 2026-12-09 in the assignment authorizes this slice despite the older draft/TODO labels in the spec/card. Shared task boards and indexes are reserved for the orchestrator.

## Handoff shell-engineer-windows -> orchestrator / qa

- Context: implement the bounded, reference-only extracted-payload validator for R0-07.
- Done: named tests written first; initial RED command launched.
- Not done: implementation, GREEN checks and independent review at this checkpoint.
- Contract/interface changed: new module-local API under development; no Core interfaces or dependencies changed.
- How to verify: locked shell-crate tests, crate format check and Clippy with denied warnings through the repository wrapper.
- Risks: pure tests do not prove native extraction bounds, OLE negotiation or generation rechecks when dispatching asynchronous work.
