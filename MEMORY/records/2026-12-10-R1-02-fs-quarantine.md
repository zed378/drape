# R1-02 Windows config quarantine and backup removal

Date: 2026-12-09 (requested record date; execution on 2026-12-10).
Role: shell-engineer-windows.
Scope: `crates/drape-shell-windows/src/config_store/quarantine.rs` only, plus this record. No shared tracking files, manifests, dependencies, desktop state or real configuration changed.

## What changed

Implemented current-config quarantine using an open read/DELETE handle, no write/delete sharing, exact revision verification, no-overwrite handle rename and an aligned variable-length `FILE_RENAME_INFO` buffer. Successful moves advance the current epoch. Failed calls receive namespace observations and the existing pure publication classifier; uncertain outcomes retain evidence and block mutation. A small rename trait supports injected native-error outcomes.

Backup removal admits recognized GUID/legacy backup names only, verifies adapter/writer/revision tokens and observed identity/content under an exclusive read/DELETE handle, then requests `FileDispositionInfo` deletion through that handle. Standard `File` RAII closes owned handles. No path-only deletion is used in production.

Spec: `MEMORY/specs/R1-02-durable-config.md`, Native Windows adapter decisions: Publication and quarantine; Outcome classification; Durability, cleanup and worker lifetime. ADR-030 and `2026-11-25-enumeration-persistence-contracts.md` govern error verification. No contract or owner-decision change.

## Named tests and observed commands

All fixtures use synthetic bytes in `config_store::test_root::TestRoot` directories. Writer/file/revision tokens are built directly; sibling stub modules are not used.

- `quarantine_moves_exact_bytes_and_leaves_current_absent`
- `quarantine_collision_is_not_moved_and_changes_nothing`
- `quarantine_with_stale_revision_is_not_moved`
- `remove_backup_requires_matching_revision` (GUID and legacy backups)
- `remove_backup_rejects_current_and_quarantine_tokens`
- `quarantine_rename_errors_require_namespace_evidence_and_block_uncertainty` (unchanged error, moved error, contradictory namespace and blocked retry)

Every Cargo command below used this PowerShell setup, with `<repo>` denoting the shared toolchain repository rather than a committed personal path:

```powershell
$env:CARGO_HOME='<repo>/.tools/cargo'; $env:RUSTUP_HOME='<repo>/.tools/rustup'; $env:PATH="$env:CARGO_HOME/bin;$env:PATH"
```

1. `rtk proxy cmd /c "scripts\cargo-windows.cmd test -p drape-shell-windows --locked config_store::quarantine"`: RED, five tests compiled and failed against `Unsupported` placeholders; 0 passed, 5 failed.
2. Same command after adding the injected-error test: RED, missing newly introduced `Rename`, `NativeRename`, `quarantine_with` APIs (E0405/E0425).
3. Same command after implementation: compile failed on incorrect `Foundation::BOOLEAN` import (E0432); corrected to the binding's bool field.
4. `rtk proxy cmd /c "scripts\cargo-windows.cmd fmt -p drape-shell-windows"`: exit 0.
5. Same targeted test command after the binding correction: exit 1, **4 passed / 2 failed**, 193 filtered out. Passed: collision preservation, stale-revision rejection, matching-revision backup removal, wrong-role deletion rejection. Failed: `quarantine_moves_exact_bytes_and_leaves_current_absent` returned `NotMoved(Conflict)`; `quarantine_rename_errors_require_namespace_evidence_and_block_uncertainty` failed when its moved-error case invoked the real rename and received `Conflict`. The unchanged-error case completed before that failure. Moved-error and indeterminate-error branches therefore remain unverified by this test.
6. `rtk proxy cmd /c "scripts\cargo-windows.cmd clippy -p drape-shell-windows --all-targets --locked -- -D warnings"`: exit 0, finished dev profile successfully.
7. `rtk proxy cmd /c "scripts\cargo-windows.cmd fmt -p drape-shell-windows -- --check"`: exit 0.

The wrapper reports missing `vswhere.exe`; compilation still completed. Incremental-cache hard-link warnings fell back to copying. No dependency download, escalation or native desktop operation was attempted. The initial record was persisted at action 17; this final update is action 20, exhausting the requested shell/file-edit budget.

## Not tested / open issues

**Unfinished:** real handle-based rename returns a sharing-conflict classification in the isolated fixture. The collision/stale checks and backup deletion work, but quarantine success is not established. Investigate the native rename access/sharing interaction, including retained root/ancestor handles, before treating this implementation as ready. No root cause was confirmed, and no weakening of confinement or mandated sharing was attempted. The fixed action budget prevents further diagnosis/reruns in this turn.

Power-loss durability, Windows 10/11 acceptance matrix with exact OS builds, device faults, arbitrary external-editor races and directory/drive alias confinement acceptance remain unproved. DPI/monitor coverage is not applicable to these filesystem operations. Full crate/workspace suites and product integration were not run. Root/ancestor confinement and generation validation use the orchestrator's existing helpers; the reader's documented drive-mapping admission blocker is unchanged. Native errors are also simulated through the injected seam; no actual storage fault is induced.

## Handoff shell-engineer-windows -> orchestrator / qa

- Review only the owned module and this record. No commit, merge, board update or DONE claim is made.
- Formatting and all-targets Clippy pass. Resolve the native sharing conflict, then rerun all six targeted tests; this is an incomplete handoff, not a green suite.
- Integrate sibling adapter modules separately. Review existing root-handle sharing if diagnosis implicates it; this task did not change those read-only helpers or any Core interface.
- QA must assess native sharing/rename/delete behavior and the preexisting confinement blocker before production admission. No icon hiding is enabled.
