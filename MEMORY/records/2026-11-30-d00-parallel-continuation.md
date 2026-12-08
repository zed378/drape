# Parallel implementation continuation

Date: 2026-11-30. Role: orchestrator/architect. Owner requests continued
parallel implementation with a maximum of 20 assistant turns per agent session.

## Ownership

- `recovery_d1`: core-engineer; only `crates/drape-core/src/recovery.rs` and d01 record.
- `icons_d2`: shell-engineer-windows; only `crates/drape-shell-windows/src/icon_worker.rs` and d02 record.
- `qa_d3`: sole sequential verifier; `.tmp/d03-qa/` and d03 record.
- Root: shared task cards, index, changelog, this record and independent source review.

All three agents acknowledged complete assignment payloads. The prior c00
dispatch blocker is historical and no longer prevents this round. Existing
dirty changes are preserved. Three inherited tasks remain WIP: R0-05, R0-06
and R1-02; the latter has no active source writer this round. Source authors
write regressions first and wait for sole QA compiled RED before behavior edits.
Graph discovery tools are absent from the enabled catalog; bounded source reads
are the fallback. Each session persists its handoff before reaching 20 turns.

No native desktop mutation, Explorer termination, real user-config operation,
production filesystem publication or App/Guard enablement occurs in this bounded
round. No commit, merge, push or DONE status is implied. Prior b04 evidence is
historical; this round's source review and verification are pending.

## Source review and verification handoff

Both authors finished within 20 assistant turns. The sole first QA session
confirmed compiled behavioral RED for both regressions, then finished at its
20-turn ceiling with no active runner. `qa_d4` acknowledged the complete
handoff and owns the sole sequential GREEN/mutation/integrated verification
queue. Completed RED stages are not repeated.

Root independently accepts both bounded source changes. R0-05 moves existing
zero-owner validation before authority, Safe and Superseded adoption; malformed
Acquire snapshots fence and malformed Fence snapshots remain Ambiguous/Pending.
R0-06 mirrors the native probe's path policy before queue admission using a
bounded allocation-free UTF-16 iteration; empty/NUL paths are unavailable,
oversized paths exceed limits, and literal unpaired UTF-16 remains accepted.
No new interface or architecture decision was required.

Named regressions:

- `zero_owner_snapshot_never_adopts_terminal_or_authority_evidence`
- `invalid_paths_are_rejected_before_queue_admission`

See [recovery author](./2026-11-30-d01-recovery-continuation.md),
[icon author](./2026-11-30-d02-icon-continuation.md),
[compiled RED handoff](./2026-11-30-d03-continuation-qa.md) and
[successor QA](./2026-11-30-d04-final-qa.md).

Focused GREEN now passes 39 recovery and 14 icon-worker tests. Both behavioral
mutations were rejected at their intended assertions; exact source hashes were
restored and both regressions returned GREEN. Locked Release, final format,
warning-denied Clippy, 319 workspace tests and 122 recovery-feature shell tests
pass. These are fresh d04 queue results. `qa_d4` reached 20 turns and transferred
the same active serial runner to `qa_d5`; completed stages are not replayed.
The existing runner completed 8 architecture boundary tests and both coverage
gates successfully. Core coverage is 2792/2919 lines (95.65%) and 3829/4065
regions (94.19%). Final documentation checks remain pending. See the
[final successor](./2026-11-30-d05-final-qa.md). Full task
acceptance still needs native recovery/Guard/IPC/App integration, filesystem
confinement/publication, provider/hydration/pixel/UI evidence and the supported
Windows build/DPI/monitor matrix. Full task statuses remain WIP.


No queue was duplicated. Both source authors and successive QA sessions honored
the 20-turn session ceilings, transferring the existing runner at session limits.
Final code gates are accepted for these bounded corrections; full R0-05/R0-06
acceptance remains WIP for the native and platform evidence above. Shared task
cards, index and changelog reflect these results. No new ADR was needed.
