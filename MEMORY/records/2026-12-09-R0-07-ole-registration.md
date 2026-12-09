# R0-07 OLE registration

Date: 2026-12-09
Role: shell-engineer-windows
Scope: `crates/drape-shell-windows/src/ole_registration.rs` only, plus this record.

## What changed

Added a portable `DropTargetApi`, opaque borrowed `WindowId` and RAII
`DropTargetRegistration`. Successful registration owns one revoke; successful
explicit detach is idempotent and prevents Drop from revoking again. Failed
registration creates no owner. Failed detach retains ownership for retry; Drop
is best effort and cannot report cleanup errors. The caller must keep the window
and OLE apartment alive through successful cleanup.

Added a Windows-only adapter accepting an already-constructed `IDropTarget` and
borrowed HWND. Its unsafe constructor documents OLE initialization on the owning
STA, message pumping, target validity, no FFI unwinding, and detach before UI
window destruction/OLE shutdown. The backend is private, native unsafe blocks
have SAFETY comments, and the matching release is RevokeDragDrop. No HWND is
destroyed and the library never initializes OLE. Existing registrations return
their registration error without being revoked or replaced.

The guard has a PhantomData<Rc<()>> thread marker. The named non-Send test uses
compile-time trait-inference ambiguity and a Send + Sync fake backend, so the
property is established by the guard rather than inherited from the fake.
No IDropTarget callbacks are implemented by this module.

Named tests: `registration_revokes_once_on_drop`,
`explicit_detach_before_window_destruction_prevents_double_revoke`,
`failed_register_leaves_nothing_to_revoke`,
`failed_detach_retains_registration_for_retry`,
`registration_is_not_send_across_threads`.

Commands use this PowerShell setup (shared toolchain supplied by the owner):

```powershell
$env:CARGO_HOME='<repo>/.tools/cargo'
$env:RUSTUP_HOME='<repo>/.tools/rustup'
$env:PATH="$env:CARGO_HOME/bin;$env:PATH"
cmd /c "scripts\cargo-windows.cmd test -p drape-shell-windows --locked ole_registration"
```

RED observed: the filtered test command exited 1 with E0432 unresolved imports
for the new API, before production implementation was added. This is the new-API
compile failure allowed by the test-first instructions.

Subsequent exact commands, using the same PowerShell environment setup:

```powershell
rtk proxy rustfmt --edition 2024 crates/drape-shell-windows/src/ole_registration.rs
cmd /c "scripts\cargo-windows.cmd test -p drape-shell-windows --locked"
cmd /c "scripts\cargo-windows.cmd fmt -p drape-shell-windows -- --check"
cmd /c "scripts\cargo-windows.cmd clippy -p drape-shell-windows --all-targets --locked -- -D warnings"
```

Observed results:

- Test command exit 0: 140 crate tests passed, including all five named new tests;
  zero failed. Doc tests: zero tests, successful. Windows native code compiled
  against windows 0.61.3. The new tests use only synthetic in-memory data.
- The direct module rustfmt command emitted no error. The crate format check
  exited 1, reporting only the pre-existing ordering of `pub mod icons;` in
  `src/lib.rs`. That file is outside ownership and was not edited.
- Clippy exited 0 for all crate targets with warnings denied.
- Each wrapper invocation emitted a `vswhere.exe` lookup warning but continued
  into Cargo; this warning did not prevent the observed compilation or checks.

## Not tested and open issues

Native registration, real HWNDs, Slint destruction, STA/message pumping, toolkit
registration conflicts, UIA, renderer behavior and the interactive Windows matrix
are not tested. OS build, DPI and monitor count are not measured because tests
are synthetic. No desktop icons, Explorer, registry, system settings or user files
are touched by the new tests. Existing crate tests also ran as required by the
verification command; no native OLE registration test was run. Portable logic
was not separately executed on a non-Windows target.

Open issue: orchestrator must resolve the unrelated lib.rs formatting order
before the crate format gate can pass. No dependency, shared documentation,
task/status or source files outside the owned module were edited. No git commit,
push, branch or worktree command was run.

## Handoff shell-engineer-windows -> orchestrator / qa

Implementation and fake regression tests are ready for review; full R0-07
acceptance is not claimed. Shared task/status/index updates remain with the
orchestrator. QA must review the borrowed HWND/STA shutdown contract and later
exercise native OLE/Slint destruction on the authorized interactive matrix.
Before UI destruction, call detach and check success; retain the live window and
apartment on failure. Run the three wrapper verification commands above after
the orchestrator resolves the unrelated lib.rs format failure. Native and
different-role review remain required.
