# Parallel continuation: sole QA queue

Date: 2026-11-30. Role: qa. Session ceiling: 20 assistant turns. Root owns
shared task/index/progress files; QA owns this record and `.tmp/b03-qa/`.
Earlier a20 results are historical evidence and are not represented as reruns.

The sequential runner uses the existing Windows/MSVC Cargo wrapper, locked
dependencies, local Rust toolchain and `CARGO_INCREMENTAL=0`. Commands, exit
codes, durations and named suite results append to `.tmp/b03-qa/results.json`.
Implementation authors own production and test edits. QA waits for explicit
regression-ready handoffs before compiled RED, then focused GREEN and serial
integrated gates after source freeze.

No validation had run at the preparation checkpoint. No native
desktop operation, Explorer termination, user configuration, commit, merge or
push is included. No DONE or complete native acceptance claim is implied.

## Compiled RED, GREEN and mutations

Both authored regressions compiled and failed at their intended assertions
before their respective production fixes:

- `recovery::tests::acquisition_failure_fences_retained_succession_before_retry`:
  returned `AcquireSnapshot` rather than `FenceSnapshot`, exit 101, one failed.
- `icon_worker::tests::invalid_pixel_requests_are_rejected_before_queue_admission`:
  impossible pixel requests occupied the queue, exit 101, one failed.

After authors froze source, all 37 `recovery::tests` and all 12
`icon_worker::tests` passed. The negative acquisition control is included.
Removing the new acquisition guard and separately bypassing the icon byte
budget both made their named regression fail at the intended assertion. Both
complete source files were restored in `finally`; before, backup and restored
SHA-256 match in the persisted mutation hash JSON files.

| Source | SHA-256 after exact restoration |
|---|---|
| recovery.rs | `ca459ee11e22e0ba1a75b146eea64988030f7671ab8adce087c8d2c141aab95b` |
| icon_worker.rs | `0619ede327bc2083ab1363c2415ee8e4f14013d636c17ee102e5f22b4a79edf2` |

The restored recovery regression passed. The serial runner then proceeds with
the restored icon regression and integrated gates. Completion remains pending
until the runner result is read; earlier gate results are not current evidence.

## Session-ceiling handoff

At this session's final checkpoint, locked workspace Release passed (36.45 s)
and workspace format check passed (3.61 s). No formatting write was needed.
Clippy and remaining gates are pending. One serial runner remains active:
`rtk proxy python -X utf8 .tmp/b03-qa/final.py`, tool process session **74561**.
Its complete gate progress persists after each command in `results.json`;
individual log files sit beside it. Do not start another verifier while this
runner is active. Root receives the queue only after this QA session stops.

If the live session handle is accessible, poll through `write_stdin` with
`session_id=74561` and empty input; no mutation remains active. If the handle
cannot transfer, inspect persisted results and the running command state, then
wait for completion before starting any successor queue. Do not replay RED,
GREEN or mutation stages: they are complete. Only rerun a failed integrated
gate after its cause is corrected, then continue the remaining gates.

Still required: read final Clippy/workspace/recovery-feature/boundary/coverage
results, summarize exact evidence, and check scoped documentation links and
whitespace after root's final shared-document update. No full native recovery,
Guard/IPC, forced-kill behavior, real desktop icon state, provider pixel/alpha
semantics, performance or Windows 10/11 DPI/monitor matrix was verified.
