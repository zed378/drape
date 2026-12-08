# Parallel implementation continuation

Date: 2026-11-30. Owner requests continued parallel implementation with at most
20 assistant turns per agent session. Root acts as orchestrator/architect under
the existing role agreement. No commit, merge, push or DONE status is implied.

## Ownership and safety

- `recovery_continue`: core-engineer; `crates/drape-core/src/recovery.rs` and b01 record.
- `icons_continue`: shell-engineer-windows; `crates/drape-shell-windows/src/icon_worker.rs` and b02 record.
- `qa_continue`: sole QA; `.tmp/b03-qa/` and b03 record; serial validation only.
- Root: shared task cards, index, changelog, this record and independent source review.

Three inherited WIP tasks remain: R0-05, R0-06, R1-02. R1-02 has no source
writer in this round; physical-root/DOS-mapping admission and native publication
remain blocked. Authors preserve all dirty changes, write regressions first and
wait for compiled RED from QA before behavior edits. Graph discovery tools are
absent from the enabled catalog; bounded RTK source reads are the fallback.

No native desktop mutation, Explorer termination, production filesystem
publication, user-config access or App/Guard enablement is authorized by this
bounded continuation. Prior a20 evidence is historical and is not current QA.

## Results

R0-05: the author found retained acquisition-time succession was ignored by
failed/indeterminate acquisition replies. Draft spec Acquire rows require
fencing before retry. Sole QA confirmed behavioral RED (AcquireSnapshot rather
than FenceSnapshot); the author then added one guarded match arm and positive/
foreign-transaction regressions. Root architect independently accepts the
bounded source correction: it grants no authority and leaves successful
snapshot reconciliation unchanged. See the [author handoff](./2026-11-30-b01-recovery-continuation.md).

R0-06: impossible requested pixel dimensions/budgets were admitted into the
bounded queue before the native probe rejected them. Sole QA confirmed the
queue-admission regression RED. Root architect approves mirroring the existing
probe preflight before enqueue, including signed native size, stride overflow
and checked byte-budget limits. The author implemented that preflight after
compiled RED; root independently accepts it against the existing native probe.
It allocates no pixel buffer and changes no raw-DIB semantics. See the
[icon author handoff](./2026-11-30-b02-icon-continuation.md).

Both source authors have finished and frozen their files within the requested
20-turn session ceilings (icon author: 20; recovery author: below 20). Sole QA
is running the serial final queue; root makes no source edits during mutation
checks. Recovery's focused module GREEN is 37 passed, zero failed; this is a
current intermediate result, not the completed integrated acceptance.

The [first sole QA record](./2026-11-30-b03-continuation-qa.md) confirms 37
recovery and 12 icon-worker tests GREEN, both behavioral mutation rejections,
exact SHA-256 restoration and both restored regressions GREEN. Locked Release
and format gates passed. That QA session reached its turn ceiling and finished
with its existing serial runner still active (session 74561); `qa_finish` then
took sole ownership of reading the remaining queue without rerunning completed
stages. The final queue passed locked Release, format, denied-warning Clippy,
315 workspace tests, 120 recovery-feature shell tests, 8 architecture boundary
tests and Core coverage/checker gates. Core lines are 2723/2855 (95.38%); region
coverage is 93.70%. See the [final QA record](./2026-11-30-b04-final-qa.md).

Root independently accepts both bounded source corrections. No new ADR or
interface change was needed: the recovery correction follows existing draft
Acquire transition rows under ADR-033, and icon preflight follows the existing
native probe arithmetic. Remaining acceptance includes native recovery,
Guard/IPC/App integration, filesystem confinement/publication, provider
hydration and pixel semantics/UI conversion, plus Windows 10/11 build/DPI/
monitor evidence. No desktop visibility mutation or production filesystem
publication occurred. Scoped documentation checks follow the final update.

Each child persists a handoff before turn 20; a fresh sole QA session takes
over only after its predecessor finishes. Full task statuses remain WIP for
native/integration and platform acceptance, regardless of bounded-subset GREEN.
