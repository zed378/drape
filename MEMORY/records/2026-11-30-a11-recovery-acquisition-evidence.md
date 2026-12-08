# R0-05 acquisition-time succession regression handoff

Date: 2026-11-30. Role: core-engineer, bounded pure recovery continuation.
This session is limited to the recovery regression test and this record. It
does not change production logic and does not execute validation commands.

## Tests-first source change

Added `acquisition_retains_succession_evidence_until_fence` in
[`recovery.rs`](../../crates/drape-core/src/recovery.rs). The test injects
matching-transaction `OwnerDead` and `ProtocolFenced(Some(owner))` evidence
while `AcquireSnapshot` is pending, confirms the acquisition effect remains
correlated, and then supplies a settled snapshot naming that responsible owner.
The expected route is `FenceSnapshot`, before any further owner mediation.

Expected RED: current production handling compares the event owner with the
kernel's `owner` field, which is not set until the acquisition snapshot arrives.
It therefore discards both events; the snapshot then routes to
`RequestOwnerRestore`, failing the test's intended
`authenticated succession evidence during acquisition must route to fencing`
assertion. This is an expectation based on source inspection, not a test result.

## Handoff

Sole QA should run the focused test and record whether it compiles and fails at
the expected behavioral assertion. No production implementation is authorized
by this test-only handoff. Native recovery, authentication, fencing settlement,
Guard/IPC, App integration, forced-kill recovery and Windows matrix evidence
remain untested. No desktop mutation, commit, merge, push or DONE is implied.
