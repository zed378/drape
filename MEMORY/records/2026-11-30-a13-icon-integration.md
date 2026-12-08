# R0-06 icon worker integration review

Date: 2026-11-30. Agent `a13_icon_integration`, shell-engineer-windows.
Session limit: 20 assistant turns. Scope: `icon_worker.rs` and this record.
No validation commands, native operations, commits, merges or pushes were run.

## Review

Reviewed the current asynchronous shell-icon request implementation against
the R0-06 acceptance and prior handoffs in `a05-icon-requests`,
`a09-integration-review` and `a10-final-qa`.

The reviewed source contains the requested late-completion fix: the pending
response receiver is optional and is taken on terminal cancellation,
completion, or disconnection. A worker that finishes after a terminal
cancellation can no longer enqueue pixels into a receiver retained by that
handle. Explicit `cancel()` remains a flag-only request; polling observes
cancellation and disconnects the receiver, while dropping the handle closes
its receiver as the fields are dropped. In-flight native work is not
interrupted, preserving the worker's native-owner lifetime. The synchronous
`load` method takes the receiver before waiting and checks the supplied
cancellation token after completion.

The deterministic regression `terminal_cancellation_disconnects_late_pixel_completion`
checks that a synthetic late send fails after terminal cancellation. The
final-QA record reports this test's compiled RED before the change, focused
GREEN afterward, and a restored-source mutation rejection. Those are inherited
QA results, not tests run by this reviewer. The current implementation matches
the specific race correction; no additional source change is justified by the
available failing-test evidence.

## Handoff and limits

No source edits were needed in this handoff. Continue the existing sole-QA
serial queue after the unrelated `manual_contains` Clippy repair described in
`a10-final-qa`; this reviewer did not inspect live process handles or run that
queue. Do not infer full R0-06 acceptance from this bounded source review or
unit tests. Provider hydration, pixel/alpha/overlay semantics, UI conversion,
performance/cache bounds and the Windows 10/11 DPI/monitor matrix remain
unverified. Native icon visibility and desktop mutation remain out of scope.
