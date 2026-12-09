# R0-09 single-instance primitive

Date: 2026-12-09
Role: shell-engineer-windows
Scope: `crates/drape-shell-windows/src/single_instance.rs` only; no App wiring or recovery coordination.

## Checkpoint

Named regression tests were written before production code: `instance_name_is_bounded_and_session_scoped`, `invalid_name_inputs_are_rejected`, `second_owner_observes_already_owned`, `dropping_owner_releases_name`.

The initial wrapper invocation is still compiling dependencies at this checkpoint. It emitted a `vswhere.exe` lookup diagnostic but subsequently reached compilation of `windows v0.61.3`. No RED/GREEN result is claimed yet.

Exact PowerShell setup, with the shared toolchain root represented as `<repo>`:

```powershell
$env:CARGO_HOME='<repo>/.tools/cargo'; $env:RUSTUP_HOME='<repo>/.tools/rustup'; $env:PATH="$env:CARGO_HOME/bin;$env:PATH"; cmd /c "scripts\cargo-windows.cmd test -p drape-shell-windows --locked single_instance::tests"
```

## Not tested / open issues

Production implementation and final verification are pending at this checkpoint. No desktop, Explorer, registry, system settings, user files or real config were accessed. No native recovery, cross-process identity, IPC, forced-kill behavior, Windows compatibility matrix, DPI or monitor behavior is established by these tests.

## Handoff shell-engineer-windows -> orchestrator / qa

Reconcile the final verification evidence below before review. This primitive never grants recovery authority. Shared task/status/index files remain the orchestrator's responsibility; no commit or merge is performed.
