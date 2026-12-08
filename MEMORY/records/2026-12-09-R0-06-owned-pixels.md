# R0-06 owned-pixel completion path

Date: 2026-12-09
Role: shell-engineer-windows
Scope: `crates/drape-shell-windows/src/icon_worker.rs` and this record.

## What changed

Added `ShellIconResponse::into_icon_bitmap`, which consumes the response DIB, checks that native dimensions exactly match the originating request, and converts through the existing caller-selected `DibAlpha` normalization. The response retains the request pixel size and byte limit so conversion cannot silently use a different budget. The operation/item request tag is returned with the owned `IconBitmap`.

Added named synthetic tests: `worker_result_converts_to_owned_top_down_bitmap`, `conversion_uses_request_byte_limit`, and `conversion_rejects_mismatched_request_dimensions`.

## Named tests and exact commands

- `$env:CARGO_HOME='<repo>/.tools/cargo'; $env:RUSTUP_HOME='<repo>/.tools/rustup'; $env:PATH=\"<repo>/.tools/cargo/bin;$env:PATH\"; cmd /c \"scripts\\cargo-windows.cmd test -p drape-shell-windows --locked icon_\"` — failed before compilation because the wrapper could not resolve crates.io (`serde_json` download; DNS/hostname unavailable).
- Same command with `--offline` — failed before compilation because the local index lacked locked `serde_json 1.0.157` (available candidates did not match).
- `$env:CARGO_HOME='<repo>/.tools/cargo'; $env:RUSTUP_HOME='<repo>/.tools/rustup'; $env:PATH=\"<repo>/.tools/cargo/bin;$env:PATH\"; cmd /c \"scripts\\cargo-windows.cmd fmt -p drape-shell-windows\"` — passed.
- `... cargo-windows.cmd fmt -p drape-shell-windows -- --check` — passed before formatting and reported the expected rustfmt differences; formatting was then applied.

## What was NOT tested

Focused Rust tests did not compile due dependency/index availability. No native calls, desktop icon mutation, Explorer process, registry/system settings, real user config, Slint conversion, performance, or Windows VM matrix were used. No full workspace, release, Clippy, or non-Windows test was run.

## Open issues

The focused suite must be rerun in an environment with the locked dependency index/cache. Independent QA should review the request-tag shape and exact-dimension boundary.

## Handoff shell-engineer-windows -> orchestrator / qa

- Done: consuming response conversion, request-budget and exact-dimension checks, three named synthetic regressions, formatting.
- QA: rerun `test -p drape-shell-windows --locked icon_` and `fmt -p drape-shell-windows -- --check` with dependencies available; inspect compile/test results.
- Shared task board and index remain orchestrator-owned.

## Orchestrator verification (2026-12-09)

After `cargo fetch --locked` outside the sandbox, `scripts/cargo-windows.cmd test -p drape-shell-windows --locked icon_` passed 20 tests, 0 failed. RED was not observed for the new API (compile failure only). The orchestrator also updated the module doc comment, which still told callers never to produce an `IconBitmap`.
