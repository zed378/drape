# R0-05 process identity

Date: 2026-12-10
Role: shell-engineer-windows
Scope: process_identity.rs only, plus this record; no desktop/config/registry changes.

## What changed

Added portable PID/session/creation-FILETIME identity validation and Windows
query/synchronization process handles. Owned process/token handles close through
RAII, including validation failures. Validated opens compare every identity field.
Waits use the retained handle; failures do not establish death. Infinite waits are
rejected. Same-user checks compare primary-token user SIDs using bounded aligned
TokenUser buffers and EqualSid. Callers must check the SID separately before
accepting a peer. No pipe peer authentication or Guard lifecycle wiring is added.

## Evidence observed

Toolchain setup for each Cargo invocation (personal checkout prefix redacted):

```powershell
$env:CARGO_HOME='<repo>/.tools/cargo'
$env:RUSTUP_HOME='<repo>/.tools/rustup'
$env:PATH="$env:CARGO_HOME/bin;$env:PATH"
```

Exact commands after that setup:

- `cmd /c "scripts\cargo-windows.cmd test -p drape-shell-windows --locked process_identity"`
  - RED: six E0433 diagnostics for the new native API, exit 1.
  - First implementation: E0432 for binding constant/type imports, exit 1.
  - Corrected imports: five passed, zero failed, 179 filtered out, exit 0.
- `cmd /c "scripts\cargo-windows.cmd fmt -p drape-shell-windows -- --check"`
  - Initial check: exit 1, formatting differences in the owned module.
- `cmd /c "scripts\cargo-windows.cmd fmt -p drape-shell-windows"`
  - Exit 0.

Named tests observed passing before final review refinements:

- identity_requires_pid_session_and_creation_time
- zero_pid_or_creation_time_is_invalid
- current_process_identity_is_stable
- validated_open_rejects_mismatched_creation_time
- current_process_is_same_user

Final review corrected SID-buffer alignment, made error cleanup uniformly RAII,
rejected invalid public identity literals, preserved wait failures as errors, and
fixed HRESULT-based NotFound classification. Final verification results are to be
appended only after execution; the above pass is not evidence for those refinements.

All wrapper invocations emitted a vswhere.exe-not-recognized diagnostic, but the
compiler and test executable ran. No sandbox denial was observed.

## Not tested / open issues

No desktop/Explorer/registry/tray operations, real config, user files, forced PID
reuse, other-user processes, process exit waits, or access-denied native scenarios
were exercised. Exact OS build, DPI and monitor count were not measured; these
process-local tests make no desktop compatibility claim. No cross-platform run.
The specification's stale draft status is superseded by the task's explicit owner
acceptance instruction. Full recovery, IPC binding and VM safety approval remain
outside this task. Independent QA review remains required.

## Handoff shell-engineer-windows -> orchestrator / qa

- Review retained-handle identity validation and SID comparison before wiring peers.
- Re-run the crate-filtered test, formatting check and all-target clippy commands.
- Update shared task/index records separately; this agent owns neither.
- No commit, push, branch or worktree command was run.
