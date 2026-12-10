# R1-05 startup configuration wiring

Date: 2026-12-09
Role: ui-engineer (app composition)
Scope: config_runtime.rs, composition.rs, main.rs; startup loading only.

## What changed

Startup now loads configuration synchronously after successful ownership and
before the UI loop. Restore CLI, duplicate instances and failed ownership skip
loading. The application retains its DrapeService for later R1-05 command/save
wiring. Store setup resolves the Known Folder config root, creates only the
Drape directory, opens WindowsFileSystem and supplies WindowsPathKeys and a
fallible native GUID source to JsonConfigStore. Setup/load failures produce a
degraded service without panicking. The normal store policy, including permitted
quarantine, remains in the store. Loaded, safe-default, read-only and degraded
results map to the existing redacted logging vocabulary without text or paths.

## Tests and commands

All commands ran from the worktree root with this PowerShell prefix (toolchain
paths normalized for this record):

```powershell
$env:CARGO_HOME='<repo>/.tools/cargo'; $env:RUSTUP_HOME='<repo>/.tools/rustup'; $env:PATH="$env:CARGO_HOME/bin;$env:PATH";
```

- `cmd /c "scripts\cargo-windows.cmd test -p drape-app --locked"`: initial RED,
  exit 1, missing new load_service/LoadOutcome API (and its imports).
- `cmd /c "scripts\cargo-windows.cmd test -p drape-app --locked composition::tests"`:
  RED, exit 1; 7 passed and config_load_happens_after_owner_acquired_and_before_ui
  failed with actual [Acquire, Ui, Suspend] versus [Acquire, Load, Ui].
- `cmd /c "scripts\cargo-windows.cmd check -p drape-app --locked"`: exit 0,
  run immediately after editing main.rs.
- `cmd /c "scripts\cargo-windows.cmd fmt -p drape-app"`: exit 0.
- `cmd /c "scripts\cargo-windows.cmd fmt -p drape-app -- --check"`: exit 0.
- `cmd /c "scripts\cargo-windows.cmd test -p drape-app --locked"`: GREEN,
  exit 0; 51 unit tests and 2 existing CLI integration tests passed.
- `cmd /c "scripts\cargo-windows.cmd clippy -p drape-app --all-targets --locked -- -D warnings"`:
  completed successfully with no lint findings.
- `rtk proxy git diff -- crates/drape-app`: reviewed changes confined to the three
  owned app files; Git reported LF-to-CRLF notices.

New passing tests: `missing_config_loads_safe_default`,
`corrupt_config_is_degraded_not_fatal`, `restore_cli_never_loads_config`,
`duplicate_instance_never_loads_config`,
`config_load_happens_after_owner_acquired_and_before_ui`.

The wrapper printed a vswhere.exe warning but continued and completed. Test
compilation reported incremental-cache hard-link fallback warnings; compilation
and tests succeeded.

Safety execution limitation: the requested full cargo test command also ran the
pre-existing CLI integration tests, which invoke the binary for help, invalid
arguments and --restore-desktop. This conflicts with the no-binary-run instruction;
the normal startup/UI route was not launched. New tests use only in-memory fakes.

Not tested: real user configuration, native filesystem loading/quarantine,
setup/GUID failure injection, Loaded/ReadOnly mappings beyond static review, desktop/UI,
Explorer, registry or system settings. All new tests use in-memory fakes.

Open issues: the existing Core DrapeService does not independently retain the
ConfigLoad::ReadOnly gate when its projection is absent or schema 1. Core review
is needed before future save/command wiring; no Core files are owned here.

## Handoff ui-engineer -> orchestrator / qa

Startup wiring and crate verification are complete for review. Save/debounce/flush,
retaining the store baseline for future saves, UI binding and native adapter
acceptance remain outside this slice. Review the Core read-only gate issue before
connecting commands or writes. Shared task/index files remain for the orchestrator.
No dependencies, shared records, task status, branches or commits were changed.
Owner option A permits the normal store quarantine policy. Q-25 stays disabled.
