# R0-05 acquisition failure reconciliation continuation

Date: 2026-11-30. Role: core-engineer (`recovery_continue`). Session ceiling:
20 assistant turns. Scope: `crates/drape-core/src/recovery.rs` and this record;
root owns shared task/index/progress files. Existing dirty work is preserved.

## Finding and tests first

The prior acquisition-time succession correction retained authenticated
`OwnerDead` / `ProtocolFenced` classifications before an acquisition snapshot
identified its owner. However, a failed acquisition reply checked only the
already-reconciled `succession` flag. Retained acquisition evidence could
therefore lead to another acquisition, or an ambiguous stop for an uncertain
reply, instead of required fencing. The draft recovery specification's
Acquire Failed/Indeterminate rows explicitly require fencing when retained
succession evidence exists; no native contract or specification was changed.

Added tests before production changes:

- `acquisition_failure_fences_retained_succession_before_retry`: matching
  `OwnerDead`, `ProtocolFenced(Some(owner))` and `ProtocolFenced(None)` versus
  definite failure, uncertainty and malformed `Done` replies all require a
  `FenceSnapshot` effect.
- `acquisition_failure_without_matching_succession_keeps_retry_policy`: no
  evidence and foreign-transaction evidence preserve bounded acquisition retry
  after definite failure and ambiguous pending after uncertainty/malformed
  replies.

Sole QA confirmed compiled behavioral RED for the first test: exit 101, one
failed test, expected assertion `acquisition failure must reconcile retained
succession before retry`, actual `Some(AcquireSnapshot)` versus required
`Some(FenceSnapshot)`. QA's log is
`.tmp/b03-qa/recovery-acquisition-red.log`. Root architect approved the narrow
correction after this RED.

## Change and handoff

A matching nonsnapshot acquisition reply now fences while
`acquisition_succession` is present, before generic retry/failure handling.
Successful classified snapshots keep the existing owner reconciliation path.
Transaction mismatch rejection and existing mediation handling are unchanged.
The fix creates no local authority, persistence or visibility command.

Sole QA owns focused GREEN, mutation checking and integrated gates; this
implementation session ran no verification command. Root performs independent
source review and updates the shared records. Named GREEN results will be in
the QA record, not inferred here.

Not tested by this author: native recovery, Guard/IPC authentication and
settlement, App wiring, forced-kill/next-start recovery, native icon state and
the supported Windows build/DPI/monitor matrix. Full R0-05 remains WIP; no
commit, merge, push, capability enablement or DONE is implied.
