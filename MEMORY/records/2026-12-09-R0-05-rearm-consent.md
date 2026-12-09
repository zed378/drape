# R0-05 explicit rearm consent

Date: 2026-12-09
Role: ui-engineer
Scope: App tray command routing and pure event-loop consent state only.

## What changed

Tray raw ID 4 now queues `AppCommand::RequestRearm`; the router doc comment and unknown-command test reflect the assigned ID. `RearmConsent` issues one pending generation/request/nonce-bound token only while suspended and after both matching Guard disarm and authority release. Confirmation consumes it once; cancellation, invalidation, eligibility loss, and generation replacement reject it. Nonce overflow fails closed. No UI dialog, recovery wiring, or production hiding was added. Production hiding remains disabled under Q-25.

Named tests: `tray_rearm_command_routes_to_request_rearm`, `rearm_requires_confirmed_token`, `stale_generation_token_is_rejected`, `duplicate_confirmation_is_rejected`, `cancelled_or_invalidated_token_is_rejected`, `rearm_is_refused_when_not_suspended`, `concurrent_second_request_preserves_pending_confirmation`, `nonce_exhaustion_refuses_without_wrapping`.

## Commands and results

All commands ran from the worktree root with `CARGO_HOME=<repo>/.tools/cargo`, `RUSTUP_HOME=<repo>/.tools/rustup`, and Cargo bin prepended to PATH.

- RED: `cmd /c "scripts\cargo-windows.cmd test -p drape-app --locked"` → expected compile failure: consent types and `RequestRearm` were not implemented yet.
- GREEN/final: `cmd /c "scripts\cargo-windows.cmd test -p drape-app --locked"` → passed, 36 unit tests and 2 CLI tests.
- `cmd /c "scripts\cargo-windows.cmd fmt -p drape-app -- --check"` → initially reported formatting differences; `cmd /c "scripts\cargo-windows.cmd fmt -p drape-app"` applied formatting; rerun of the check passed.
- `cmd /c "scripts\cargo-windows.cmd clippy -p drape-app --all-targets --locked -- -D warnings"` → passed.

The wrapper printed a `vswhere.exe` warning, but all final requested checks completed successfully. Cargo also reported an incremental-cache hard-link fallback during testing.

## Not tested

No dialog, event-loop wiring, real desktop operations, Explorer, registry, user config, native recovery, or VM spike. All test state is synthetic and in memory.

## Open issues

The read-only Core prototype has payload-free `Event::Rearm` and currently rejects it unconditionally. R1-05 must add reviewed request-id propagation and integrate this consent result with recovery's matching disarm/release obligations and fresh-baseline protocol. The owned App module is not wired yet.

## Handoff ui-engineer -> orchestrator / qa

Pure consent and tray routing are implemented and the requested App checks pass. Orchestrator owns shared task/index updates and QA review. Preserve Q-24: only explicit tray/Settings command plus confirmation supplies consent; ordinary Hide and automatic/timed activity never do.
