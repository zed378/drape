# Bounded parallel recovery and publication follow-up

Date: 2026-11-26. Roles: orchestrator/architect (root), core-engineer
(`recovery_next`), shell-engineer-windows (`persistence_next`), QA (`qa_parallel`).

## Authority and ownership

The owner requested continued parallel implementation, limited to 20 turns per
agent session. The two existing WIP tasks, R0-05 and R1-02, were handed off from
the prior session owners. No third implementation task was opened. The shared
working tree already contained uncommitted recovery/path-key code and associated
records/specification changes; these were preserved. No commit, merge or push is
part of this checkpoint.

The implementation owners have disjoint files. Core owns only
`crates/drape-core/src/recovery.rs` and its new follow-up record. Windows owns
only `crates/drape-shell-windows/src/config_publication.rs`, its additive module
export and its new record. QA owns its new evidence record and temporary runners.
Root owns task/continuity files and architecture scope review. Graph tools were
not exposed in `ALL_TOOLS`; scoped source reads were used as the permitted
fallback. No additional tools were installed.

## Approved bounded scope

- R0-05: preserve pending suspension-write correlation and the settled recovery
  handoff on duplicate Restore. Loss events retain their distinct fencing and
  suspension semantics. The experimental module remains governed by ADR-033;
  no public port is promoted or native visibility operation added.
- R1-02: a pure shell-local publication/quarantine outcome classifier implements
  the existing native adapter specification's evidence table. Native success
  remains committed despite later observation failure. Missing, contradictory
  or insufficient evidence remains indeterminate. No filesystem mutation,
  native API call, receipt fabrication or production FileSystem adapter is added.

Both authors stage tests before implementation; the sole QA owner runs the
sequential verification queue, including Core RED evidence before its fix.
Results must be read from the [QA record](./2026-11-26-parallel-follow-up-qa.md),
not inferred from authored tests or earlier checkpoints.

## Review and completion

The Core author finished the first session in 13 tool calls; the Windows author
finished its first session in 18 and a fresh corrective session in 12. The first
QA session ended within the 20-turn limit and handed its stopped queue and
prepared runner to `qa_final`. No verification process or mutation crossed that
handoff. The succeeding sole QA owner launched the final sequential runner only
after both sources were frozen again.

Root's architect review accepted the narrow duplicate-Restore guard against
dispatch rule 4. It preserves the pending effect identifier and the settled
handoff while loss/supersession events retain their separate interruption paths.
QA confirmed three behavioral regressions RED before implementation.

The classifier initially missed two quarantine evidence conflicts. Architect
review found that an inferred move could coexist with affirmative unchanged
destination/no-adapter-mutation claims. Author review found that later target
absence did not establish an unchanged preoperation destination. QA reproduced
both incorrect outcomes before correction. The fixes reject the contradictory
move evidence and require an affirmative unchanged-destination baseline for
inferred no-move. Native success still returns Committed before observation
classification. Architect and independent QA static review accepted the bounded
correction. Focused GREEN passed 16 recovery and 14 classifier tests. Both
load-bearing mutations failed their intended named tests, and exact-byte source
restoration was confirmed before the final gates. The second QA session ended
in 18 tool calls with no mutation active; `qa_completion` observes the same
sequential final runner rather than starting competing Cargo commands.

Final evidence was read back from the completed runner and QA record: locked
Release build, format check, denied-warning Clippy, 220 workspace tests and eight
architecture boundary tests passed. Core line coverage is 92.28% (1,483/1,607),
above the 80% gate. The persisted endpoint is `complete` with
`source_hashes_match=true`; QA independently rehashed all three frozen source
files and confirmed the same hashes. The final observer session used 12 tool
calls. No mutation remains active. Root could not access the original child
process handle after handoff; completion evidence is the persisted stage log,
its full command logs and the successful independent observer.

Neither full task is DONE. Native filesystem confinement and
publication, authenticated recovery adapters, complete recovery transitions,
App/Guard integration and the Windows 10/11 VM matrix remain outstanding.
Production hiding remains disabled.

## References

- [Recovery follow-up](./2026-11-26-R0-05-coordination-follow-up.md).
- [Publication classifier](./2026-11-26-R1-02-publication-classifier.md).
- [Recovery specification](../specs/R0-05-native-icon-recovery.md).
- [Persistence specification](../specs/R1-02-durable-config.md).
- [Previous QA baseline](./2026-11-26-parallel-continuation-qa.md).

No new architecture decision or specification deviation is introduced by these
scopes. They implement existing dispatch and outcome-classification rules.

## Documentation checks

Root's final read-back checked 149 local Markdown links across the eight touched task/index/
changelog/new-record documents; no missing target was found. Scoped
`git diff --check` passed. The checks did not run application tests or establish
native behavior. Task/index/changelog changes retain the previous local work
and distinguish these bounded reviewed slices from full task completion.

The whole-tree `git diff --check` additionally reports a pre-existing two-space
Markdown hard break in `MEMORY/specs/R0-05-native-icon-recovery.md:7`. That file
was already modified before this continuation and was not edited by it. The
follow-up's scoped diff check and all eight document whitespace scans are clean.
The read-back confirmed that the task card and board both contain the final
220-test/92.28% checkpoint. Mutation stages deliberately store expected outcome
`nonzero` and actual exit 101; they are expected rejections, not failed gates.
