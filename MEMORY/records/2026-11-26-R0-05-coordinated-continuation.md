# R0-05: recovery retry reacquisition continuation

Date: 2026-11-26. Role: core-engineer (`recovery_continue`), taking the
`recovery_next` handoff. This session stops at the owner's 20-turn ceiling.
R0-05 remains WIP; no commit, merge, DONE or native acceptance is implied.

## Scope and evidence

Owned only `crates/drape-core/src/recovery.rs` and this record. Existing dirty
changes were preserved. Graph tools were unavailable; bounded RTK source reads
were used. References are [draft 6](../specs/R0-05-native-icon-recovery.md),
[ADR-033](../DECISIONS.md),
[previous integration](./2026-11-26-R0-05-budget-integration.md), and its linked
architecture, migration, Windows integration, security and coding standards.

The source allowed a Restore retry after Suspended/Ambiguous to reuse remembered
authority for a new WriteRestorePending, contrary to draft-6 dispatch rule 7 and
the retry transition table. Root approved tests-first correction of this route.
Three regression tests were written before implementation:

- `restore_retry_reacquires_before_using_retained_authority`
- `restore_retry_uses_fresh_owner_and_authority_classification`
- `restore_retry_cannot_replenish_exhausted_acquisition_allowance`

The existing `duplicate_restore_keeps_matching_write_failure_observable` test was
retained, with its obsolete direct-write expectation corrected to AcquireSnapshot.
Sole QA `qa_continue` reported behavioral RED for all three new tests and the
corrected existing regression (both command exits 1). The author executed no tests.

## Review finding and required completion

The first implementation put an Idle/Suspended/Ambiguous reacquisition branch in
generic `interrupt()`. Architect review correctly rejected this broad placement:
HostLost rule 10 and ExternalChange rule 9 have specialized authority-held routes
that must retain RestorePending behavior. The final fix must move reacquisition
into Event::Restore only, after its duplicate guard, guarded by no write prohibition
and no terminal Safe. It must set restore_only/purpose Restore before acquire.
Remove the generic interrupt branch and its comments.

Narrow `restore_retry_reacquires_before_using_retained_authority` to explicit
Restore for suspended and ambiguous paths; retain stale/duplicate correlation and
fresh snapshot matrix coverage. Narrow exhausted-budget testing to Restore/Start.
Add a separate regression asserting HostLost and ExternalChange from Suspended
with retained authority still request WriteRestorePending and retain their flags.

QA had already started the approved remove-branch mutation when this review
arrived. A subsequent author correction script failed its exact-text precondition
before writing anything. A read confirmed the mutation block was absent with its
comments retained. QA was immediately asked to restore exact bytes and hand the
source back before correction. No final-source correctness or GREEN acceptance is
claimed here. The next session must establish source ownership and actual state
with QA before editing. This is a checkpoint, not accepted implementation evidence.

## Handoff core-engineer to architect / QA / orchestrator

- Done: actual failed-write/failed-fence regression paths, behavioral RED, initial
  implementation, explicit architect finding, no native effects.
- Not done: narrow correction, specialized-loss regression, focused GREEN,
  final-source mutation, format and integrated gates, independent acceptance.
- Contract/interface changed: none. No production port, schema or capability.
- How to verify: sole QA runs `restore_retry_`, corrected duplicate regression,
  all recovery tests, then sequential workspace gates and a mutation removing
  only the final explicit-Restore retry admission branch.
- Risks: source may still be in QA mutation state until QA confirms exact-byte
  restoration; full recovery protocol and Windows/native matrix remain pending.
