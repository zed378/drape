# Next parallel implementation round

Date: 2026-11-27. The owner requested continued parallel implementation with
at most 20 assistant turns per agent session. Root acts as orchestrator and
architect under ADR-029. Existing dirty changes are preserved.

## Ownership

The same two tasks remain WIP. R0-05 passes from `recovery_resume` to
`recovery_continue`, owning only `crates/drape-core/src/recovery.rs` and its
new implementation record. R1-02 passes from `publication_resume` to
`publication_continue`, owning only
`crates/drape-shell-windows/src/config_publication.rs` and its new record.
`qa_continue` owns the sole sequential verification queue and its new record.
Root owns shared task and continuity files. Sessions hand off by 20 turns;
replacement sessions continue from persisted checkpoints.

## Scope and verification

Authors identify spec-backed bounded work and obtain architect scope review
before production edits. Regressions precede production changes, with sole QA
running compiled behavioral RED, focused GREEN, meaningful mutations with exact
source restoration, and integrated gates after both source freezes.
Graph tools are unavailable in the catalog; bounded RTK fallback is used.
No skill is needed for these Rust implementation changes.

Architect-approved scopes: latch accepted settled Safe before owner mediation,
preserving fresh owner routing and permanently forbidding renewed visibility
work; and add shell-local owned-temporary cleanup reservation under live
writer/root/object validation and the shared namespace gate. Cleanup retains
evidence on uncertainty and tombstones positively settled objects without
evicting identities or weakening registry bounds. No Core interface changes.

Both authors completed within their 20-turn session ceilings and froze source.
Sole QA confirmed both compiled behavioral RED assertions before production;
the unaccepted-Safe negative regression passed before production. Root architect
accepts both bounded source changes against the existing specifications.
The [initial QA record](./2026-11-27-parallel-next-qa.md) persists the handoff
from `qa_continue` to fresh sole QA session `qa_next_finish`, which owns the
[final queue record](./2026-11-27-parallel-next-final-qa.md).
Implementation detail and limits are in the
[recovery record](./2026-11-27-R0-05-next-implementation.md) and
[cleanup record](./2026-11-27-R1-02-next-implementation.md).

Focused GREEN passes 44 recovery and 42 publication tests. QA added two
negative assertions proving that stopped quarantine and publication deny
cleanup. Both behavioral mutations were rejected by compiled regressions,
and complete source bytes were restored with matching SHA-256 hashes.
Integrated results are pending. Native desktop recovery, filesystem durability and
App/Guard integration remain incomplete. No commit, merge, push or DONE is
implied by this round.

## Sequential QA session continuation

`qa_next_finish` handed off at its 20-turn ceiling with the serial runner still
active. It completed focused GREEN, mutations, locked Release and format.
`qa_complete_queue` continues by inspecting that same runner's persisted
results, without starting a second verification queue. Final Clippy, workspace,
boundary and coverage evidence remains pending at this checkpoint.
Root checked 181 local links across nine current/shared Markdown files, all
resolving, and scoped shared whitespace checks passed.

## Final result

The same serial runner completed, and `qa_complete_queue` confirmed no runner
remains active. See the [final QA record](./2026-11-27-parallel-next-final-qa.md).
Locked Release, format, warning-free Clippy, all 276 workspace tests and all
8 architecture boundary tests pass. Core coverage is 2522/2647 lines (95.28%)
and 93.58% regions; the complete-source inclusion checker passes. Both source
hashes match the exact bytes restored after the two rejected mutations.

Both implementation sessions and all three sequential QA sessions handed off
within their individual 20-turn ceilings. No verification queues overlapped.
Root architect accepts both bounded changes; QA independently verifies their
behavior. No new architecture decision or acceptance waiver was needed.
Shared board/cards, index and changelog now record the result.

R0-05 and R1-02 remain WIP: native ownership/IPC/Guard, actual filesystem
confinement/durability, App/Guard integration, forced-kill recovery and the
Windows 10/11 DPI/monitor matrix remain untested. No native operation, commit,
merge, push or DONE is implied. Earlier pending statements are chronological
checkpoints superseded by this final result.
