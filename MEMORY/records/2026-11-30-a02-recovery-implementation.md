# R0-05 retain supersession through responsible-owner mediation

Date: 2026-11-30. Role: core-engineer (`a02_recovery`), continuing the existing
R0-05 WIP handoff from `recovery_continue`. Agent 2 of the owner's requested ten
sessions; maximum 20 assistant turns per session. Existing dirty work is retained.

## Scope and source review

The pure recovery prototype recorded an accepted `Superseded` snapshot only
after responsible-owner routing. An Other/Uncertain owner therefore received
mediation before the permanent visible-only latch was retained. A later Active
snapshot could erase observed supersession from downstream recovery eligibility.

Architect `a01_architect` approved retaining accepted settled supersession before
owner mediation under [draft-6 dispatch rule 9 and invariant 12](../specs/R0-05-native-icon-recovery.md).
Record identity, positive settlement, authority/revalidation and reconciled
succession checks still precede acceptance. Owner mediation still precedes local
write or cleanup. No Core port, schema, capability or native effect changes.

## Tests-first checkpoint

Authored before production edits:

- `superseded_snapshot_survives_owner_mediation_and_record_regression`: both
  Other and Uncertain owners, Normal/Restore purposes and Done/Failed/Indeterminate
  mediation replies, then an Active snapshot. Supersession must remain latched
  through suspension persistence and the read-budget wrapper handoff.
- `unaccepted_superseded_snapshot_never_latches_visible_only`: unsettled and
  zero-epoch snapshots fence without installing supersession; a valid Active
  snapshot preserves its ordinary route without a manufactured latch.

Sole QA `a04_initial_qa` confirmed compiled behavioral RED: one test failed at
the intended `visible_only` assertion for Other(11), Normal, Done; the Rust
failure was behavioral, not a compilation failure. Only after that result did
the author move the existing accepted Superseded latch before owner routing,
after the existing record, settlement, authority and succession gates.

Source is now frozen for focused GREEN, formatting and mutation/integrated QA.
The author ran no verification commands under ADR-029. No post-change pass is
claimed by this implementation checkpoint.

## Handoff core-engineer to QA/orchestrator

Run `rtk proxy scripts/cargo-windows.cmd test -p drape-core --locked superseded_snapshot_survives_owner_mediation_and_record_regression`
and `unaccepted_superseded_snapshot_never_latches_visible_only`, then the full
recovery/workspace gates. QA owns scoped rustfmt for the authored regressions.
A behavioral mutation restoring the old Superseded latch placement must fail
the positive regression. Restore source bytes exactly after mutation and record
hashes. The authored session finishes at turn 19, within its 20-turn ceiling.

Native authority, identity, durable recovery, Guard/IPC, App integration,
forced-kill recovery and Windows 10/11 DPI/monitor evidence remain untested.
This pure slice demonstrates no desktop restoration. No native operation,
commit, merge, push or DONE is implied. Graph tools were unavailable; bounded
RTK source reads were used. No new decision or safety waiver is requested.
