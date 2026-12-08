# R0-05 acquisition-time succession fix handoff

Date: 2026-11-30. Role: core-engineer. This bounded source change follows the
compiled behavioral RED in [a14](./2026-11-30-a14-acquisition-red-qa.md).
Only `crates/drape-core/src/recovery.rs` and this record were edited. No
validation command, native operation, commit, merge or push was performed.

## Change

`RecoveryPrototype` now retains owner identity from matching-transaction
`OwnerDead` and `ProtocolFenced` events received while an `AcquireSnapshot`
effect is pending. A settled owner classification consumes that evidence:
matching `Other(owner)` or matching owner absence routes to `FenceSnapshot`; a
different classified owner discards stale evidence and follows the existing
owner path. `Uncertain` retains the evidence for a later classification.
Conflicting succession identities are treated fail-closed and request fencing
at the next classifiable snapshot. Transaction mismatches remain ignored.

The implementation adds no native calls, persistence, authority grant or
visibility effect. The evidence remains an adapter-classified input; this
prototype does not authenticate it.

## Handoff

- Done: narrow production fix after the named compiled RED; source tests remain
  unchanged.
- Not done: focused GREEN, unrelated/stale/conflicting evidence regression
  coverage, mutation check, integrated gates, native protocol and VM evidence.
- Contract/interface changed: no public interface; private prototype state in
  `recovery.rs` now retains acquisition-time owner evidence.
- How to verify: sole QA runs the focused `acquisition_retains_succession_evidence_until_fence`
  regression first, then adds stale-owner coverage if needed before green/mutation.
- Risks / limits: the pure kernel accepts classifications from its caller and
  cannot prove their authenticity, ordering or process identity. No production
  recovery or desktop-safety acceptance follows from this change.
