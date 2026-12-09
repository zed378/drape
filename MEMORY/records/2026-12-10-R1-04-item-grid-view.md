# R1-04 item grid view

Date: 2026-12-10
Role: ui-engineer
Scope: Slint item-grid component and platform-free Rust adapter in the owned UI files.

## What changed

Added `ItemGridView` with `ItemCell` model data, fixed cell sizing, focus-scope key forwarding, accessible cell role/label, selection/focus styling, and foreground colour input. Exported it from `baseline.slint`. Added `ItemGridAdapter` and key-name mapping; the adapter rebuilds a Slint `VecModel<ItemCell>` and returns `ItemGrid` commands without executing them. Added the three requested unit tests.

## Named tests and commands

- `key_names_map_to_grid_keys_and_unknown_keys_are_ignored`
- `cells_reflect_focus_and_selection`
- `commands_are_returned_not_executed`
- `cmd /c "scripts\\cargo-windows.cmd test -p drape-ui --locked"` -> 25 passed, 0 failed.
- `cmd /c "scripts\\cargo-windows.cmd fmt -p drape-ui -- --check"` -> initially reported formatting differences; ran `fmt -p drape-ui`.
- `cmd /c "scripts\\cargo-windows.cmd clippy -p drape-ui --all-targets --locked -- -D warnings"` -> completed with exit 0. The build wrapper emitted its existing `vswhere.exe` lookup message; Slint emitted a deprecation warning that exported `ItemGridView` does not inherit `Window`.

Commands used the repository-local toolchain under `<repo>/.tools/cargo` and `<repo>/.tools/rustup` through `scripts\\cargo-windows.cmd`.

## What was NOT tested

No window creation, renderer run, UI Automation/Narrator behavior, native keyboard focus, DPI matrix, drag/drop, or Windows desktop integration was tested. The Slint compiler warning about exporting a non-Window component remains.

## Open issues

The Slint compiler reports the existing deprecation warning for exporting `ItemGridView` without inheriting `Window`; the component is intentionally a reusable view rather than a top-level window.

## Handoff ui-engineer -> orchestrator / qa

- Context: R1-04 item-grid view and adapter are implemented in the owned files.
- Done: model, key forwarding, accessible cells, adapter mapping, requested tests, locked crate test and clippy evidence.
- Not done: native/runtime UI matrix and visual/accessibility acceptance.
- Contract/interface changed: `crates/drape-ui/ui/item_grid.slint` exports `ItemCell` and `ItemGridView`; `crates/drape-ui/src/item_grid_view.rs` exposes adapter and key mapping.
- How to verify: run `cmd /c "scripts\\cargo-windows.cmd test -p drape-ui --locked"`, `fmt -p drape-ui -- --check`, and `clippy -p drape-ui --all-targets --locked -- -D warnings` from the worktree root.
- Risks / surprises: Slint emits the non-Window export deprecation warning; no desktop or native APIs are touched.
