# R0-07: High-contrast query capability and neutral preferences

Date: 2026-12-09
Role: core-engineer + shell-engineer-windows
Scope: the six source/test files assigned for R0-07-capabilities and this record.

## Changes

- Added false-by-default `PlatformCapabilities.high_contrast_query` and neutral `AccessibilityPreferences { high_contrast: bool }` in Core.
- Windows capabilities advertise the existing read-only reader only under Windows. Other capabilities remain disabled.
- Shell conversion discards scheme names and preserves reader errors. Native implementation and module declarations are unchanged.
- Fake capabilities carry the new flag unchanged; tests cover default, explicit false, and explicit true support.
- Repository construction-site search found only default-based literals; no `#[non_exhaustive]` change is needed.
- The owner explicitly authorized these Core additions in the current assignment; the older spike spec's no-Core-change boundary is superseded for this bounded task. Shared decision/spec updates belong to the orchestrator.

## Test evidence

Every Cargo command uses the repository wrapper. PowerShell setup (paths normalized for this record):

```powershell
$env:CARGO_HOME='<repo>/.tools/cargo'
$env:RUSTUP_HOME='<repo>/.tools/rustup'
$env:PATH="$env:CARGO_HOME/bin;$env:PATH"
```

Observed RED commands, before production edits:

- `cmd /c "scripts\cargo-windows.cmd test -p drape-core --locked capabilities_default_has_no_high_contrast_query"`: E0609, new capability field absent.
- `cmd /c "scripts\cargo-windows.cmd test -p drape-shell-windows --locked accessibility_settings::tests"`: E0422/E0425/E0560, new preferences type, conversion function and capability field absent. Tests did not execute.
- `cmd /c "scripts\cargo-windows.cmd test -p drape-test-support --locked --test capabilities"`: E0609/E0560, new capability field absent.

Named regression tests: `capabilities_default_has_no_high_contrast_query`, `windows_capabilities_report_high_contrast_query_only_with_reader`, `high_contrast_reader_maps_to_neutral_preferences_without_scheme_name`, `high_contrast_reader_preserves_query_failure`, `fake_capabilities_preserve_high_contrast_query_support`. A non-Windows capability-off test is also present.

GREEN verification completed:

- `cmd /c "scripts\cargo-windows.cmd fmt -p drape-core -p drape-shell-windows -p drape-test-support"`: passed.
- `cmd /c "scripts\cargo-windows.cmd test -p drape-core --locked"`: passed; `capabilities_default_has_no_high_contrast_query` passed with the crate's other tests.
- `cmd /c "scripts\cargo-windows.cmd test -p drape-shell-windows --locked -- --skip config_filesystem::tests --skip reading_current_high_contrast_succeeds"`: 148 passed, 9 filtered; fake conversion, query error, Windows capability/read-only reader type, and the pure conversion tests passed. The native filesystem and live setting query were skipped.
- `cmd /c "scripts\cargo-windows.cmd test -p drape-test-support --locked"`: passed; `fake_capabilities_default_to_unsupported`, `fake_capabilities_preserve_explicit_partial_support`, and `fake_capabilities_preserve_high_contrast_query_support` passed, as did the other test binaries.
- `cmd /c "scripts\cargo-windows.cmd fmt --all -- --check"`: passed.
- `cmd /c "scripts\cargo-windows.cmd clippy -p drape-core -p drape-shell-windows -p drape-test-support --all-targets --locked -- -D warnings"`: passed.
- `cmd /c "scripts\cargo-windows.cmd test -p drape-shell-windows --locked high_contrast_reader_maps_to_neutral_preferences_without_scheme_name"`: 1 passed, 156 filtered.
- `cmd /c "scripts\cargo-windows.cmd test -p drape-shell-windows --locked windows_capabilities_report_high_contrast_query_only_with_reader"`: 1 passed, 156 filtered.

The wrapper emitted a `vswhere.exe` diagnostic during runs but continued to Cargo; each command's final result above is from the captured process output/exit status.

## Not tested

No live high-contrast reader, desktop, Explorer, icons, tray, registry, settings, real user configuration, or personal files were exercised. Existing native filesystem tests and the live high-contrast test will be excluded from shell execution. No UI/App wiring, non-Windows runtime, renderer/UIA/Narrator, DPI/monitor matrix, or resource measurements. No full-workspace execution is planned under the per-crate restriction.

## Open issues

The requested workspace Clippy check was scoped to the three assigned crates per the instruction to run Cargo only for assigned crates. Shared task/index/decision updates are reserved for the orchestrator. Graph tools were unavailable; discovery used repository-local searches.

## Handoff core-engineer + shell-engineer-windows -> orchestrator / qa

- Review the Core contract addition and notify implementers; wire the App conversion in the separate assigned task.
- Review fake-based test evidence and the scoped verification results appended below.
- Keep R0-07's interactive acceptance distinct from these deterministic tests. Do not mark the whole spike DONE from this change.
