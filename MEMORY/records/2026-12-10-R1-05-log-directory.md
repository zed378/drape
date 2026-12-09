# R1-05 log directory

Date: 2026-12-10
Role: shell-engineer-windows
Scope: `crates/drape-shell-windows/src/log_directory.rs`

## What changed

Implemented basename-only local log directory access. `open_default` resolves `FOLDERID_LocalAppData` with `SHGetKnownFolderPath` and an RAII `CoTaskMemFree` owner on Windows; `open_at` is the test/adapter constructor. Append, list, and delete validate exact daily-log names, skip invalid entries, bound listing to 1024 entries, reject directories and reparse/symbolic links, and return I/O errors.

## Named tests and commands

- `rejects_names_with_separators_dots_or_wrong_shape`
- `append_creates_then_appends_bytes`
- `list_returns_only_basenames_and_skips_directories`
- `delete_removes_only_the_named_log`
- Additional directory and bounded-list tests.
- `cmd /c "scripts\\cargo-windows.cmd test -p drape-shell-windows --locked log_directory"` → 6 passed.
- `cmd /c "scripts\\cargo-windows.cmd fmt -p drape-shell-windows -- --check"` → passed.
- `cmd /c "scripts\\cargo-windows.cmd clippy -p drape-shell-windows --all-targets --locked -- -D warnings"` → passed.

## What was not tested

The Windows Known Folder branch and Windows reparse-point behavior were not executed in this environment. No desktop, Explorer, registry, user configuration, or personal path was touched.

## Open issues

None observed in the targeted checks.

## Handoff shell-engineer-windows -> orchestrator / qa

Review the Windows-only Known Folder and append-open flags on the target Windows build. The synthetic tests run against a worktree-created temporary directory only.
