# R0-05 newly observed Safe survives responsible-owner mediation

Date: 2026-11-27. Role: core-engineer (`recovery_continue`), taking the existing
R0-05 WIP handoff from `recovery_resume`. The owner requested parallel
implementation with a maximum of 20 assistant turns per agent session.
Existing dirty work and branch are preserved; no commit, merge or DONE is implied.

## Architect-approved scope

The pure ADR-033 prototype routes a fresh authenticated settled `Safe` snapshot
through responsible-owner mediation before recording its permanent terminal
latch. If that mediation completes or fails, a later snapshot claiming `Active`
can therefore reopen suspension writes for the same transaction.

Root architect approved the bounded invariant-14/23 correction against
[draft-6](../specs/R0-05-native-icon-recovery.md): record accepted settled Safe
before owner routing, while preserving mediation precedence, identity/settlement
validation and the requirement for local authority before cleanup. Terminal Safe
must survive a later record-phase regression; this adds no native effect or
production integration and changes no Core port, schema or capability.

## Tests-first checkpoint

Two regressions were authored before production changes:

- `newly_observed_safe_survives_owner_mediation_and_record_regression`: Other
  and Uncertain owners, Normal/Restore entry, Done/Failed/Indeterminate replies,
  followed by a regressed Active snapshot. Matching cleanup must begin with
  DisarmGuard, never WriteRestorePending, and rearm remains rejected.
- `unaccepted_safe_snapshot_never_establishes_terminal_cleanup`: unsettled and
  invalid-zero-epoch Safe classifications fence without installing terminal
  cleanup; a subsequent accepted Active snapshot retains its suspension route.

The author runs no verification commands. Sole QA owns compiled behavioral
RED before production, focused GREEN, formatting, a mutation moving the Safe
latch below owner routing, and integrated gates.

Sole QA confirmed compiled behavioral RED at the positive regression's cleanup
assertion: `Other(11), Normal, Done`, actual `WriteRestorePending`, expected
`DisarmGuard`. The initial wrapper did not capture the child exit code correctly;
the failed Rust assertion and Cargo failed-test summary establish RED. The
negative regression passed before production (one named test, exit 0).

Only after those results did the author move the accepted Safe latch before
owner routing, leaving cleanup after owner mediation. Source is frozen for
QA GREEN/format/mutation/integrated gates. No passing post-change test is claimed
by this implementation checkpoint.

## Limits and handoff

This remains an experimental pure coordination correction. Native ownership,
identity, settlement, durable recovery, Guard/IPC, App integration, forced-kill
behavior and the Windows 10/11 DPI/monitor matrix remain untested. It does not
demonstrate actual desktop restoration. R0-05 remains WIP; no requirement is
waived. Graph tools were unavailable; bounded RTK source reads were used.

### Handoff core-engineer → QA/orchestrator · 2026-11-27

- Done: tests-first positive/negative regressions and architect-approved Safe
  latch placement, preserving owner mediation before cleanup. Author session
  remains within the 20-turn ceiling.
- Not done: post-change verification and complete native/protocol acceptance.
- Contract/interface changed: none; experimental pure prototype behavior only.
- How to verify: run both new named tests, recovery suite and workspace gates;
  moving the Safe latch back below owner routing must fail the positive test.
  Restore exact source bytes and verify matching hashes after mutation.
- Risks: native snapshots remain caller classifications; actual authority and
  restoration are neither implemented nor demonstrated by this correction.
