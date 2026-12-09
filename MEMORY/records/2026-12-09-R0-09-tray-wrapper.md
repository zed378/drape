# R0-09 Windows tray wrapper

- Date: 2026-12-09
- Role: shell-engineer-windows
- Scope: `crates/drape-shell-windows/src/tray.rs`

## What changed

Added UTF-16 bounded tray tooltip validation, callback decoding, generation-aware registration state, fakeable `TrayApi`, and an RAII registration that deletes the icon on shutdown/drop. Added the Windows Shell_NotifyIconW adapter with bounded callback delivery, a hidden message-only callback window, and a hidden top-level receiver for the `TaskbarCreated` broadcast. The wrapper does not hide or show desktop icons.

## Named tests and commands

Toolchain setup uses `CARGO_HOME=<repo>/.tools/cargo` and `RUSTUP_HOME=<repo>/.tools/rustup`, with `<repo>/.tools/cargo/bin` on PATH; commands ran from the repository root through `scripts\cargo-windows.cmd`.

- `tooltip_longer_than_shell_limit_is_rejected`
- `tray_callback_decoder_ignores_unknown_and_oversized_values`
- `registration_deletes_icon_exactly_once_on_drop`
- `taskbar_recreated_re_adds_icon_once_for_current_generation`
- `events_after_shutdown_are_ignored`
- `failed_add_never_claims_a_registration`

Observed test-first command, before the implementation existed: `scripts\cargo-windows.cmd test -p drape-shell-windows --locked tray` → compile failed because the test names referenced the not-yet-implemented API.

Observed post-implementation command: `scripts\cargo-windows.cmd test -p drape-shell-windows --locked tray` → 6 passed, 0 failed, 154 filtered out.

Initial formatting check `scripts\cargo-windows.cmd fmt -p drape-shell-windows -- --check` reported formatting differences. `scripts\cargo-windows.cmd fmt -p drape-shell-windows` applied formatting.

Initial lint command `scripts\cargo-windows.cmd clippy -p drape-shell-windows --all-targets --locked -- -D warnings` failed on unnecessary mutable references, manual `.ok()` conversion, and needless test argument borrows. Those issues were corrected; final reruns are pending.

The wrapper prints `'vswhere.exe' is not recognized as an internal or external command` before Cargo output. Cargo itself ran and produced the results recorded above.

## What was NOT tested

No interactive Windows tray/menu or Explorer restart behavior was exercised. No desktop icons, Explorer process, registry, system settings, personal config, or real user files were touched. Native callback delivery and taskbar broadcast handling still need manual Windows validation.

## Open issues

The window/message integration is compile-checked only; it has not been observed with the app's message pump. A context-menu event is decoded and queued, but menu presentation and app event-loop wiring are outside this file/task slice.

## Handoff shell-engineer-windows -> orchestrator / qa

- Context: R0-09 native tray wrapper implementation is ready for review after final local verification.
- Done: bounded portable validation/decoder/state, fake lifecycle tests, native Shell_NotifyIconW and RAII window wrappers.
- Not done: app/event-loop integration, tray menu UI, manual Windows matrix.
- Contract/interface changed: `TrayApi`, `TrayRegistration`, `TrayEvent`, `TrayState`, `TrayIconSpec`, and `WindowsTray` in `crates/drape-shell-windows/src/tray.rs`.
- How to verify: `scripts\cargo-windows.cmd test -p drape-shell-windows --locked tray`; `scripts\cargo-windows.cmd fmt -p drape-shell-windows -- --check`; `scripts\cargo-windows.cmd clippy -p drape-shell-windows --all-targets --locked -- -D warnings`.
- Risks / surprises: `TaskbarCreated` is received by an additional hidden top-level window because Windows does not broadcast it to message-only windows; verify queue delivery in the selected message pump.
