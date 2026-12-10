# R1-02-fs-temporary: Windows temporary output

Date: 2026-12-09
Role: shell-engineer-windows
Scope: `crates/drape-shell-windows/src/config_store/temporary.rs` only; no shared files or dependencies changed.

## Checkpoint

The six requested regression tests were written before production changes. Fixtures use only `config_store::test_root::TestRoot` and directly constructed tokens, independently of other adapter stubs. The replacement test closes the original handle, removes the fixture file and creates replacement bytes at the same name.

Named tests:

- `create_is_exclusive_and_collision_is_already_exists`
- `single_complete_write_then_sync_then_repeat_write_rejected`
- `cancelled_write_poisons_temporary`
- `cleanup_removes_owned_temporary_and_is_idempotent`
- `cleanup_never_deletes_foreign_replacement`
- `writer_mismatch_is_invalid_token`

## Commands and observed results

Commands run from the worktree root with this environment setup (toolchain paths normalized for the record):

```powershell
$env:CARGO_HOME='<repo>/.tools/cargo'
$env:RUSTUP_HOME='<repo>/.tools/rustup'
$env:PATH="$env:CARGO_HOME/bin;$env:PATH"
cmd /c "scripts\cargo-windows.cmd test -p drape-shell-windows --locked config_store::temporary"
```

Initial RED command: compilation was still running at this checkpoint, last reporting compilation of `windows v0.61.3`; no test outcome claimed. The wrapper also printed a `vswhere.exe` not-recognized diagnostic before compilation proceeded.

## Not tested / open issues

At this checkpoint: no observed RED/GREEN outcome, formatting result or Clippy result yet. Native Windows build and storage model were not measured; `WindowsFileSystem::open` requires fixed local NTFS. No Windows 10/11 matrix, power-loss survival, hostile interference, injected short writes, sync failure or cancellation during a native write has been established. No desktop, Explorer, registry, production configuration or personal files were accessed by tests.

## Handoff shell-engineer-windows -> orchestrator / qa

- This is an early durable checkpoint required by the action budget, not a completion claim.
- Review the final source and append observed verification results before integration.
- Keep shared task/index/changelog updates with the orchestrator; no commit, branch, push or worktree operations were performed.


## Implementation and final observed verification

Implemented exclusive create with collision mapping and retained identity, lifecycle-guarded single complete write with cancellation/error poisoning, sync without closing the handle, and identity-checked deletion through an owned or exclusively reopened handle. Cleanup refuses an indeterminate lifecycle. Native handle use is borrowed synchronously with a SAFETY comment; Rust File owns closure.

The initial RED run completed: 0 passed, 6 failed. Five tests reached the Unsupported stubs. The foreign replacement fixture instead failed during std::fs::rename with sharing violation 32; its setup was corrected to close, remove and recreate the fixture file at the same name. Its final observed status is included below.

Final commands submitted after implementation, with the environment setup above:

```powershell
cmd /c "scripts\cargo-windows.cmd fmt -p drape-shell-windows"
cmd /c "scripts\cargo-windows.cmd test -p drape-shell-windows --locked config_store::temporary"
cmd /c "scripts\cargo-windows.cmd fmt -p drape-shell-windows -- --check"
cmd /c "scripts\cargo-windows.cmd clippy -p drape-shell-windows --all-targets --locked -- -D warnings"
```

Observed output after the initial wrapper diagnostic:

```text
'vswhere.exe' is not recognized as an internal or external command,
operable program or batch file.
   Compiling drape-shell-windows v0.1.0 (<worktree>\crates\drape-shell-windows)
warning: hard linking files in the incremental compilation cache failed. copying files instead. consider moving the cache directory to a file system which supports hard linking in session dir `\\?\<worktree>\target\debug\incremental\drape_shell_windows-0c9i3o03bui8j\s-hoxybydfkb-1qbp7x9-working`

warning: `drape-shell-windows` (lib test) generated 1 warning
    Finished `test` profile [unoptimized + debuginfo] target(s) in 9.60s
     Running unittests src\lib.rs (target\debug\deps\drape_shell_windows-ef4eb64f1695c59b.exe)

running 6 tests
test config_store::temporary::tests::writer_mismatch_is_invalid_token ... ok
test config_store::temporary::tests::single_complete_write_then_sync_then_repeat_write_rejected ... ok
test config_store::temporary::tests::cancelled_write_poisons_temporary ... ok
test config_store::temporary::tests::cleanup_never_deletes_foreign_replacement ... ok
test config_store::temporary::tests::create_is_exclusive_and_collision_is_already_exists ... ok
test config_store::temporary::tests::cleanup_removes_owned_temporary_and_is_idempotent ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 193 filtered out; finished in 0.05s

'vswhere.exe' is not recognized as an internal or external command,
operable program or batch file.
'vswhere.exe' is not recognized as an internal or external command,
operable program or batch file.
    Checking windows-link v0.1.3
    Checking drape-core v0.1.0 (<worktree>\crates\drape-core)
    Checking windows-strings v0.4.2
    Checking windows-result v0.3.4
    Checking windows-threading v0.1.0
    Checking windows-core v0.61.2
    Checking windows-collections v0.2.0
    Checking windows-numerics v0.2.0
    Checking windows-future v0.2.1
    Checking windows v0.61.3

```

The verification process was still running when the action budget ended. GREEN, format check and Clippy are not claimed unless their success appears explicitly in the output above. QA must collect the process result and rerun any incomplete gates.

Remaining acceptance: independent QA/native review, supported Windows build/storage matrix, fault-injected short writes and sync failures, and integration with the other adapter submodules. No shared helper or field changes were required. Full task completion and merge status remain with the orchestrator.

