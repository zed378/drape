# R1-05 config startup assembly blocked by load mutations and missing adapter

Date: 2026-12-10

Role: core-engineer / shell-engineer-windows (adapter assembly)

Scope: read-only startup assembly in `crates/drape-app/src/config_runtime.rs`.
Result: stopped at the task's explicit quarantine stop condition; implementation is unfinished.

## What changed

Added this record only. The `config_runtime.rs` placeholder remains unchanged.
No production load was executed, no real config was accessed, and no desktop or system state was changed.

## Findings

- `crates/drape-infrastructure/src/config/store.rs`, `JsonConfigStore::run_load`
  (line 133), does not have read-only load semantics. For corrupt current input,
  it obtains a GUID, acquires a writer (line 158), and calls `quarantine_current`
  (line 166) before attempting backup recovery. A deterministic successful GUID
  source would permit that move; leaving saving unwired does not prevent it.
  The task explicitly permits stopping and recording this finding instead of
  proceeding without directory-preservation evidence.
- `crates/drape-shell-windows/src/config_filesystem.rs` explicitly states that it
  does not implement Core `FileSystem` (line 3). Its `WindowsConfigReader` offers
  `open` and `read_current` only, with production confinement blockers documented
  at the top of the module. There is no existing Windows `FileSystem` implementation
  to pass to `JsonConfigStore::new`. Adding a new adapter is outside this task's
  two-file assembly scope.
- `WindowsPathKeys` does implement Core `PathKeys` in
  `crates/drape-shell-windows/src/path_keys.rs` (line 25).
- A LocalAppData Known Folder helper exists as
  `log_directory::native::local_app_data`, but `native` is private (line 175).
  The public `LogDirectory::open_default` creates directories, so it cannot serve
  as read-only config-location discovery. The Desktop Known Folder helper is
  for desktop enumeration, not the LocalAppData config root. No helper was called.
- `docs/ARCHITECTURE/02-DATA-MODEL.md` specifies schema 1 and
  `%LOCALAPPDATA%/Drape/config.json`; its normal load policy includes quarantine.
  This task's stricter read-only startup requires a separate non-mutating boundary.

## Named tests and commands

No tests were added or run after the stop condition. In particular,
`missing_config_loads_safe_default`, `valid_schema1_fixture_loads`, and
`invalid_config_is_degraded_and_directory_unchanged` are not implemented and
have no RED/GREEN evidence. No synthetic directory or fixture was created.

Static discovery commands run from the worktree included:

```powershell
rtk proxy rg -n 'impl .*FileSystem for|impl .*PathKeys for|SHGetKnownFolderPath|FOLDERID_LocalAppData' crates/drape-shell-windows/src
rtk proxy rg -n 'fn run_load|fn next_id|acquire_writer|quarantine_current|fn recover|fn load|next_guid' crates/drape-infrastructure/src/config/store.rs
rtk proxy rg -n 'impl.*FileSystem|trait FileSystem|mod native|fn local_app_data|config_runtime' crates/drape-shell-windows/src crates/drape-core/src/ports.rs crates/drape-app/src/main.rs
rtk git status --short
```

Results: searches exposed the definitions and mutation path described above;
the initial worktree status was clean. Graph tools were unavailable in the
session's tool inventory, so discovery used bounded local reads and `rg`.

## Not tested

No Cargo test, format, or Clippy command was run because implementation stopped
before code changes. No build or passing-test claim is made. Directory preservation,
missing/valid startup, backup handling, read-only/newer-schema service outcomes,
and native confinement remain unverified. No sandbox failure was encountered.

## Open issues

1. Provide a reviewed read-only `FileSystem` adapter or another approved
   non-mutating load boundary before assembling startup. Denying GUID generation
   alone would depend on the store's current call ordering and would not supply
   the missing Windows `FileSystem` implementation.
2. Expose a read-only LocalAppData helper from Shell, or retain the task-authorized
   `config_root() -> None` TODO fallback until that helper is available.
3. Resume tests first against the approved boundary. Saving requires a real GUID
   source and separate wiring; it must remain disabled for this startup slice.

## Handoff core-engineer / shell-engineer-windows -> orchestrator / qa

- Context: the requested existing adapter is absent, and the existing JSON load
  path can mutate the config directory on corrupt input.
- Done: inspected the task's named code/data-model sources and recorded the
  blockers without calling the load path or changing implementation.
- Not done: all startup APIs, regression tests, Cargo verification, and composition wiring.
- Contract/interface changed: none.
- How to verify: inspect `JsonConfigStore::run_load`, the introductory contract of
  `config_filesystem.rs`, and the private `log_directory::native` module.
- Risks / surprises: `load` can quarantine even when no caller wires `save`;
  `WindowsConfigReader` is an experimental seam, not a Core port implementation.
- Orchestrator follow-up: assign the prerequisite boundary/helper work and record
  the blocked status in shared tracking. QA must verify invalid input leaves
  synthetic directory names and bytes unchanged before integration.
