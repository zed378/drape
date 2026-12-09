# R0-07 Drape chooser presentation model

Date: 2026-12-09
Role: ui-engineer
Scope: `crates/drape-ui/src/drape_chooser.rs` only, plus this record.

## What changed

Implemented and verified the pure chooser model. This record was initially persisted before production implementation while the RED command was running, then updated with observed results.

Behavior: opaque generic IDs, clamped Up/Down, Home/End, Enter focus request, Escape cancellation, case-insensitive accumulated title-prefix search, selection reconciliation on list replacement, and display titles bounded to 128 Unicode scalar values including an ellipsis. The model uses no OS, Slint, handles, I/O, clock, or unsafe code. The caller handles native focus and cancellation; navigation, Enter and Escape clear type-ahead, and an explicit reset supports caller-controlled timing. A mismatching prefix restarts from the most recent character. Type-ahead is bounded to 128 scalar values. Display bounding does not bound the original title used for matching.

The user explicitly accepted the R0-07 spec on 2026-12-09; its checked-in Draft status and TODO card are stale relative to that authorization. Shared files are reserved for the orchestrator.

## Named tests and commands

Tests written first:

- `chooser_selects_any_drape_without_mouse`
- `arrow_keys_wrap_or_clamp_consistently`
- `type_ahead_selects_by_title_prefix_case_insensitively`
- `removed_selected_drape_moves_selection_safely`
- `empty_chooser_yields_no_focus_request`
- `reordered_and_renamed_selection_preserves_opaque_id`
- `display_titles_are_bounded_without_changing_focus_identity`
- `escape_cancels_and_navigation_resets_type_ahead`

Every Cargo command uses the following PowerShell setup, with the shared toolchain paths normalized as requested:

```powershell
$env:CARGO_HOME='<repo>/.tools/cargo'; $env:RUSTUP_HOME='<repo>/.tools/rustup'; $env:PATH="$env:CARGO_HOME/bin;$env:PATH"
```

- `cmd /c "scripts\cargo-windows.cmd test -p drape-ui --locked drape_chooser"`: RED, exit 1; compiler reported 66 errors for the new API absent before implementation, including missing `DrapeChooser`, `ChooserAction`, `ChooserOutcome`, and `MAX_DISPLAY_TITLE_CHARS`.
- `cmd /c "scripts\cargo-windows.cmd test -p drape-ui --locked"`: GREEN, exit 0; all eight named tests passed, zero failures; zero doc tests.
- `cmd /c "scripts\cargo-windows.cmd fmt -p drape-ui"`: exit 0; formatted the owned module.
- `cmd /c "scripts\cargo-windows.cmd fmt -p drape-ui -- --check"`: exit 0.
- `cmd /c "scripts\cargo-windows.cmd clippy -p drape-ui --all-targets --locked -- -D warnings"`: exit 0.
- `rtk git status --short`: only the owned module modified and this record untracked.
- `rtk git diff --check`: exit 0, no whitespace errors before the final record update.
- `rtk git diff -- crates/drape-ui/src/drape_chooser.rs`: reviewed the bounded diff; 345 added lines replace the placeholder.

Each wrapper invocation printed `'vswhere.exe' is not recognized as an internal or external command, operable program or batch file.` The wrapper continued and Cargo reached the compiler/tests; all final verification exit codes above were observed as 0. No wrapper change or sandbox escalation was needed.

Graph discovery tools were unavailable in the exposed tool catalog; used bounded repository reads. No external skill files were read, per the user's restriction. No native desktop operations or user configuration accesses were performed.

## Not tested

Actual tray/Settings integration, native focus delivery and restoration, Slint rendering, UIA/Narrator, high contrast, DPI/monitor configurations, Windows host behavior and resource measurements. This isolated model does not establish the interactive case `R07-keyboard-tray-settings-drape-focus` or complete R0-07.

## Open issues

No remaining implementation failure observed in this bounded scope. IDs must uniquely identify entries; the caller supplies their identity semantics. Display truncation counts Unicode scalar values rather than grapheme clusters. Matching uses Unicode lowercase rather than locale-specific collation or full Unicode case folding. Wrapper discovery diagnostic needs orchestrator/release-engineer triage if it affects other environments.

## Handoff ui-engineer -> orchestrator / qa

- Context: bounded implementation of the pure keyboard chooser model, authorized by the owner.
- Done: tests written first and observed RED; implementation; eight GREEN tests; crate formatting and denied-warning Clippy; record saved.
- Not done: native/UI integration and independent review; shared task/index updates reserved for the orchestrator. No commit, push or merge performed.
- Contract/interface changed: new chooser API confined to `drape-ui::drape_chooser`; Core unchanged.
- How to verify: run the crate-scoped locked tests, format check and denied-warning Clippy through the wrapper.
- Risks / surprises: shared task/spec statuses lag the user's acceptance; the orchestrator owns all shared board/index updates. Do not mark the overall R0-07 task DONE from this model alone.
