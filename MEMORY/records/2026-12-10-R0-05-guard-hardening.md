# R0-05 Guard deadline and launch binding hardening

Date: 2026-12-10
Role: shell-engineer-windows
Scope: Guard native transport, strict serve CLI, server owner polling and regression tests. Only the three owned Guard source files and this record changed.

## What changed

- Required nonzero u64 `--generation` and exactly 32 hexadecimal characters for `--challenge`; duplicate, missing and malformed values are refused. Serve binds the supplied generation and decoded challenge; transaction remains 1.
- A dedicated reader thread creates and owns the pipe connection. Decoded outcomes use a capacity-2 sync channel; command and write-result queues have capacity 1. Replies are serialized between reads, avoiding unsafe handle transfer or cloning. Receive uses an absolute deadline and `recv_timeout` against the same Instant epoch as the server clock.
- EOF and BrokenPipe classify as Closed; other read errors classify as Invalid. A live owner's handle is polled without waiting so IPC owns the heartbeat deadline.
- Added the requested in-process named-pipe tests with fake restoration, pure CLI tests, and an in-memory receive deadline test. No real desktop operations, user configuration, registry or Explorer manipulation were performed. The Guard binary was never run.

## Verification checkpoint

All cargo commands use the worktree wrapper with shared local toolchain setup in PowerShell:

```powershell
$env:CARGO_HOME='<repo>/.tools/cargo'; $env:RUSTUP_HOME='<repo>/.tools/rustup'; $env:PATH="$env:CARGO_HOME/bin;$env:PATH"
cmd /c "scripts\cargo-windows.cmd test -p drape-guard --locked"
```

- RED before production changes: test command above exited 1; 21 passed, 4 failed. `serve_cli_accepts_per_launch_binding` failed because the new flags were refused. `in_process_arm_ready_disarm_round_trip`, `mismatched_owner_never_gets_ready_ack`, and `silent_owner_times_out_into_restore` each failed with native error 5, PermissionDenied, on the synthetic pipe client connection. No native behavioral RED was established.
- An escalated retry of the same command was requested because of the sandbox denial; no command executed: `Rejected("approval request failed")`.
- Post-change verification is pending at this checkpoint; results will be appended before handoff.

## Not tested / open issues

- Native pipe round-trip, mismatched-owner and silent-owner behavior requires a run with permission to connect the synthetic pipe; test compilation alone is not behavioral evidence.
- No desktop/VM matrix, resource measurements, production Guard launch, App launcher or random challenge generation was tested. Production hiding remains disabled under Q-25. Tests use deterministic synthetic bindings.
- Native synchronous accept and reply writes retain their preexisting lack of cancellation/deadlines. A reader blocked on a silent open client can remain until EOF/error or Guard process exit; dropping the transport never joins that blocked reader and cannot prevent restoration.
- Independent QA review and task/index updates are the orchestrator's responsibility.

## Handoff shell-engineer-windows -> orchestrator / qa

- Review only the owned Guard changes. Rerun all three named pipe regressions outside the restricted sandbox; use fake restoration only and never run the Guard binary.
- Run the crate-scoped locked tests, fmt check and clippy with warnings denied. No dependency or shared task/memory-index files were changed; no commits were made.

## Final observed verification

The PowerShell toolchain setup above was used for every cargo command below.

- `cmd /c "scripts\cargo-windows.cmd fmt -p drape-guard"`: exit 0; formatting applied only to the owned changed source files.
- `cmd /c "scripts\cargo-windows.cmd test -p drape-guard --locked"`: post-change exit 1; 24 passed, 3 failed, 27 total. Named passing regressions: `serve_cli_accepts_per_launch_binding`, `serve_cli_requires_unique_valid_launch_flags`, `broken_pipe_and_eof_are_closed_but_invalid_data_is_invalid`, `receive_deadline_expires_with_live_silent_in_memory_reader`. Existing `closed_connection_and_heartbeat_deadline_restore`, `disarm_flow_ends_disarmed`, and `arm_must_match_expected_generation_transaction_and_challenge` also passed. All three requested native pipe tests compiled but failed at synthetic client connection with PermissionDenied (OS error 5); no native GREEN is claimed.
- `cmd /c "scripts\cargo-windows.cmd clippy -p drape-guard --all-targets --locked -- -D warnings"`: exit 0.
- The wrapper emitted a `vswhere.exe` lookup message on cargo invocations but continued to the actual Rust tool; exit results above were observed. The post-change test build also reported incremental-cache hard-link warnings and fell back to copying.
- Windows build, DPI and monitor count were not measured: this was crate-level synthetic testing, not desktop or VM evidence.
- No commits, dependencies, shared records/indexes or task board edits. Native behavioral validation is unfinished; the orchestrator/QA must rerun the three native regressions with synthetic pipe connection permission.
- `cmd /c "scripts\cargo-windows.cmd fmt -p drape-guard -- --check"`: exit 0. `rtk proxy git diff --check`: exit 0.
