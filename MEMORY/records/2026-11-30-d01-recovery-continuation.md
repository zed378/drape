# R0-05 zero-owner snapshot continuation

Date: 2026-11-30. Role: core-engineer (`recovery_d1`). Session ceiling:
20 assistant turns; this handoff is persisted before that ceiling. Root owns
shared task cards and indexes. All pre-existing dirty work is preserved.

## Finding and test-first evidence

The pure coordination prototype checked `OwnerClass::Other(0)` after adopting
snapshot authority and terminal Safe/supersession evidence. A malformed owner
could therefore close a transaction or permanently constrain recovery before
its snapshot was rejected. Root architect approved moving this existing
zero-owner validation ahead of evidence adoption, using the same malformed
snapshot paths as unsettled work and invalid authority epochs. No interface
or native behavior is introduced.

The regression `zero_owner_snapshot_never_adopts_terminal_or_authority_evidence`
was written before production edits. Its matrix covers Safe/Superseded,
Acquire/Fence, and absent/retained authority. It asserts that rejected evidence
never establishes authority, terminal Safe or supersession, and a subsequent
valid Active snapshot continues to WriteRestorePending.

Sole QA `qa_d3` confirmed compiled behavioral RED: one failed test, exit 101,
with the intended assertion `zero owner must not establish terminal Safe`.
Compilation succeeded. Only after that result was the minimal production fix
applied: reject a zero responsible-owner identity in the existing early
malformed-snapshot guard and remove the now-unreachable late check.

## Handoff

Source is frozen for sole QA GREEN and mutation verification. To mutate the
load-bearing guard, remove only `|| value.owner == OwnerClass::Other(0)` from
the early validation condition. The named regression must fail; restore the
exact original source bytes before continuing. This author ran no build,
format, test or coverage command; current GREEN and integrated results belong
to the QA record and must not be inferred from this handoff.

Not tested here: native recovery, Guard/IPC/App integration, real icon state,
forced-kill or next-start recovery, filesystem publication, or Windows 10/11
build/DPI/monitor acceptance. R0-05 remains WIP. No commit, merge, push,
capability enablement or DONE status is implied.
