# Resumed parallel recovery and publication implementation

Date: 2026-11-27. The owner requested parallel implementation with at most 20
turns per agent session. Root acts as orchestrator and architect under ADR-029.
The dirty workspace and branch are preserved; no commit, merge, push or DONE
is implied.

## Ownership and approved scope

The same two tasks remain WIP. `recovery_resume` takes R0-05 from
`recovery_nov27`, owning only `crates/drape-core/src/recovery.rs` and its new
implementation record. `publication_resume` takes R1-02 from
`persistence_nov27`, owning only
`crates/drape-shell-windows/src/config_publication.rs` and its new record.
`qa_resume` owns the sole sequential verification queue and its new QA record.
Root owns shared task/continuity files. Each session must hand off within 20
assistant turns; any replacement session continues the persisted queue.

The previous queue stopped on a recovery format mismatch after a Release
build. The recovery owner found that mismatch already corrected in the dirty
source; QA must verify it again. Architect-approved recovery scope puts fresh
Other/Uncertain owner classification before retained terminal Safe cleanup,
preserving permanent visibility closure and pending cleanup obligations.
Architect-approved publication scope requires operation-specific unchanged
namespace evidence before a BeforeMutation result releases admission. Proof
that no adapter call ran cannot override missing or contradictory identity
evidence; this establishes no compare-and-swap guarantee against outside writers.

Authors write regressions first; sole QA executes RED before implementation.
Focused GREEN, meaningful behavioral mutations with exact-byte restoration and
integrated gates follow source freeze. Graph tools are unavailable in the tool
catalog, so bounded RTK fallback reads are used. No installed skill applies to
these Rust correctness changes.

## Evidence and limits

Both compiled behavioral RED checks failed at their intended assertions before
production edits. Authors then implemented their approved fixes and froze source.
Architect source review accepts both narrow changes; focused GREEN, mutations
and integrated verification are pending in a fresh sole QA session,
`qa_resumed_finish`, after `qa_resume` reached its 20-turn handoff. See the
[initial QA record](./2026-11-27-parallel-resumed-qa.md),
[recovery record](./2026-11-27-R0-05-resumed-implementation.md) and
[publication record](./2026-11-27-R1-02-resumed-implementation.md).
Historical test totals are not rerun evidence. No desktop visibility, Explorer, registry, process or user-config
operation is included. Native recovery/filesystem adapters, App/Guard
integration and the supported Windows matrix remain pending.

## Source review and focused evidence

Root architect accepts the bounded branch movement and operation-specific
pre-mutation proof checks against existing specifications. Sole QA reports
42 recovery and 38 publication tests passing. Both newly added regression
assertions reject their behavioral mutations; exact-byte source restoration
is verified by hashes. Locked integrated gates, boundaries and coverage are
still pending; see the [final QA record](./2026-11-27-parallel-resumed-final-qa.md).

## Final acceptance for this bounded round

The sole sequential QA queue is complete; see the
[final QA evidence](./2026-11-27-parallel-resumed-final-qa.md). Both new compiled
regressions passed after their respective tests-first RED results. Full affected
suites pass: 42 recovery and 38 publication tests. Both behavioral mutations
were rejected by the new assertion regressions, with exact-byte backup and
restoration hashes matching.

Locked Release, format, denied-warning nonincremental Clippy and all 270
workspace tests pass. All 8 architecture boundaries pass, including real Cargo
dependency mutation checks. Core line coverage is 95.06% (2464/2592), with
93.24% region coverage; the 80% threshold and complete-source report check pass.
Root architect accepts both bounded corrections; sole QA independently verifies
their behavior. No new architecture decision or acceptance waiver was needed.

Root checked local links and scoped whitespace in shared continuity files and
resumed records, and verified the final source hashes match QA's restored bytes.
Implementation authors handed off at their stated 20-turn ceilings. The first
QA session handed off at 20 turns; its fresh successor completed the same
sequential queue within its own 20-turn ceiling, with no verification active at
handoff or completion. The previous dirty baseline remains preserved.

R0-05 and R1-02 remain WIP for their full acceptance: native adapters, real
identity/confinement/durability and IPC, App/Guard integration, forced-kill
recovery and the Windows 10/11 DPI/monitor matrix remain untested. No commit,
merge, push, desktop mutation or DONE status is implied.

## Final documentation verification

Root verified both final source SHA-256 values against the QA record and checked
177 local links across 9 resumed/shared Markdown files: no broken links or
unexpected trailing whitespace. Whole-worktree `git diff --check` reports one
inherited two-space Markdown hard break in the already-dirty recovery spec,
line 7; it is outside this round and was preserved. Scoped whitespace checks
cover this round's continuity files; no unrelated formatting repair is implied.
