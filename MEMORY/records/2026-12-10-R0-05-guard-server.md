# R0-05 Guard server

Date: 2026-12-10
Role: shell-engineer-windows
Scope: Implement the transport-agnostic `drape-guard` GuardServer driver and regression fakes; keep the executable refusing readiness.

## What changed

- Added `FrameTransport`, `OwnerWatch`, `Restorer`, and `MonotonicClock` ports plus bounded `GuardServer::run` outcomes.
- Validated the peer before consuming frames, validated the expected generation/transaction/challenge before `Arm`, translated GuardLoop effects into acknowledgements and restoration, and restored on owner loss, closed/invalid frames, send failure, and iteration exhaustion.
- Added the required regression tests and additional binding, deadline, send-failure, and closed-transport coverage.
- Documented that native process-identity and pipe wiring remains future work; `main` still exits 2 without readiness.

## Named tests and exact commands

- RED first: `<repo>/scripts/cargo-windows.cmd test -p drape-guard --locked guard_server::tests` — compilation failed because the new transport/driver API was not yet implemented.
- GREEN: `<repo>/scripts/cargo-windows.cmd test -p drape-guard --locked guard_server::tests` — 8 passed, 0 failed.

## What was NOT tested

Native Windows process identity, authenticated named-pipe transport, real desktop icon state, Explorer, registry, and process termination were not exercised. The wrapper reported that `vswhere.exe` was unavailable, although the Rust test build completed.

## Open issues

Native wiring with `process_identity` and `guard_pipe` remains pending. Production icon hiding remains disabled under Q-25.

## Handoff shell-engineer-windows -> orchestrator / qa

- Context: R0-05 Guard server logic is implemented behind transport and owner/restorer/clock fakes.
- Done: peer-first validation, binding validation, bounded receive loop, GuardLoop effect execution, restoration on armed failures, required regression tests.
- Not done: native process identity, named-pipe adapter wiring, VM evidence.
- Contract/interface changed: `crates/drape-guard/src/guard_server.rs` defines the transport-agnostic GuardServer ports and outcomes.
- How to verify: run the focused command above; then run the crate-wide locked test, format check, and clippy commands.
- Risks / surprises: wrapper environment lacks `vswhere.exe`; no native command was run.
