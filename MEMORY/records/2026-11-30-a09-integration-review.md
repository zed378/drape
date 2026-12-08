# Integration source review and remaining-task readiness

Date: 2026-11-30. Agent a09_integration_review (9 of 10), architect/integration
reviewer. This session is limited to 20 assistant turns and owns only this
record. Implementation, specifications and shared task/continuity files remain
read-only except the explicit root handoff below. No verification, native
operation, commit, merge or push was run.
Graph tools are unavailable; bounded RTK source and document reads were used.

## Material reviewed

- [Operating rules](../../CLAUDE.md), [task conventions](../../TASKS/00-TASK-CONVENTIONS.md),
  [current execution record](./2026-11-30-ten-agent-continuation.md) and
  [Rust migration cards](../../TASKS/RUST-MIGRATION.md).
- [Initial architecture review](./2026-11-30-a01-architecture-review.md),
  [native source review](./2026-11-30-a06-native-review.md),
  [icon author handoff](./2026-11-30-a05-icon-requests.md) and
  [reader author handoff](./2026-11-30-a03-filesystem-implementation.md).
- [Icon worker](../../crates/drape-shell-windows/src/icon_worker.rs),
  [native config reader](../../crates/drape-shell-windows/src/config_filesystem.rs),
  [persistence specification](../specs/R1-02-durable-config.md),
  [Windows integration](../../docs/PLATFORM/00-WINDOWS-INTEGRATION.md),
  [data model](../../docs/ARCHITECTURE/02-DATA-MODEL.md),
  [testing](../../docs/TESTING/00-TESTING-STRATEGY.md) and
  [security](../../docs/SECURITY/00-SECURITY-AND-PRIVACY.md).

## R0-06 icon source review: correction requested

The bounded shell-local design preserves request identity, the existing finite
request queue and one response slot per pending handle. Submission uses
try_send rather than waiting for extraction. Polling uses try_recv and consumes
one result; the synchronous compatibility API shares the submission path.
Pending cancellation/Drop never interrupts or frees in-flight native owners,
and worker Drop still joins. Raw DIB semantics and UI conversion remain gated.
Completed caller-retained handles/results are not a globally bounded pixel cache;
the author correctly documents this limit.

One concrete late-completion retention race requires correction before accepting
the cancellation behavior. In PendingShellIcon::try_receive, the cancelled branch
sets finished, drains the response once and leaves its Receiver connected. A
worker can pass its last cancellation check, then race with this empty drain,
and send an Ok pixel response afterward. The terminal cancelled handle retains
those unseen bytes; later polling returns Unavailable without draining them.
This is resource retention, not exposure of a stale result to UI.

Minimal correction sent to root: hold the Receiver in an Option and take/drop it
when cancellation becomes terminal, and after terminal receive/disconnect. A late
send then fails and drops its payload on the sending side. Explicit cancel may
remain a flag-only request until polling/Drop, provided that boundary is stated.
A deterministic private test can consume cancellation while the synthetic
channel is empty, then verify that sending a synthetic DIB fails because the
receiver is disconnected. No live native race or UI operation is necessary.
Final behavioral evidence remains the sole QA queue's responsibility.

Root authorized an ownership handoff from completed a05 to a09, acting as
shell-engineer-windows only for icon_worker.rs. Root takes independent source
review of that correction. The deterministic
terminal_cancellation_disconnects_late_pixel_completion regression is now
authored first. Sole final QA a10 observed its compiled intended assertion RED
(one failed, exit 101) before production edits and released this correction.
The response now uses Option<Receiver>; terminal cancellation, result and
disconnection take/drop it. Synchronous load takes its receiver before the
blocking receive. The deterministic regression's constructor was mechanically
adapted to Some(response), preserving its assertion and event order.
Source is frozen for scoped rustfmt, focused GREEN and mutation/integrated QA.
Root owns independent final source review of this correction. Reader review
remains read-only; this author/reviewer executes no verification commands.

## R1-02 reader review checkpoint

After a08 froze production, this reviewer reread read_current and its
reserve_read_bytes helper. ACCEPT for the bounded allocation correction:
file-size conversion is checked, required byte count uses checked addition and
a signed-capacity ceiling, initial/growth/revision-copy capacity is reserved
fallibly, and allocation failure returns a typed error. Existing exact EOF,
before/after stamp and cancellation checks remain. The new native tests cover
writer conflict, retained root rename/delete plus release, and directory leaves;
their execution and results remain sole QA obligations. This source acceptance
does not close the R2 native matrix or the alias concern below. The reader has
no mutation interface or App capability.

An additional redirected-root verification gap was sent to root and a08.
GetDriveTypeW reporting fixed storage plus an NTFS handle does not by itself
prove that a drive-letter prefix is the physical volume boundary. A local
SUBST/DOS alias can hide intermediate ancestors from root_chain. Retained file
handles do not pin the textual drive mapping used by later root.join opens;
the leaf-volume comparison alone cannot distinguish another directory on the
same volume after a mapping change. This is a source-derived confinement gap,
not a performed drive-mapping experiment.

Root requested a minimal fail-closed mapping/final-root identity check, such as
rejecting redirected/unknown QueryDosDeviceW targets before admitting the root.
If that cannot be reviewed and verified within this bounded slice, it remains a
production-confinement blocker. Do not claim redirected-root rejection solely
from drive type. No drive mapping or system setting was modified by this review.

The flat backup/quarantine versus legacy subdirectory contradiction remains in
BACKLOG and is not resolved here. Current-only reading selects neither layout.

## Remaining acceptance and board handoff

Recommended statuses after final QA, rather than new completion claims:

- R0-06 returns to partial REVIEW only after icon correction/source review,
  focused GREEN, meaningful mutation and final integrated gates. Full acceptance
  still needs verified pixel/alpha/overlay semantics, provider/source/UI handoff,
  no-hydration and cold/warm performance/cache evidence on the Windows matrix.
- R0-05 remains WIP for full protocol/spec joint acceptance under ADR-033,
  owner decisions Q-24 to Q-26, real identity/authenticated IPC/Guard adapters,
  crash boundaries and supported Windows recovery evidence. The pure Superseded
  fix does not open native production hiding.
- R1-02 remains WIP for the real mutation-capable FileSystem adapter, root and
  token exclusion/confinement evidence, publication/backup/quarantine outcome
  matrix, durability limits, layout decision and full legacy/App integration.
  A read-only helper does not satisfy atomic persistence acceptance.
- R0-04 still needs actual Slint host/matrix evidence; R0-07 depends on that
  accepted host baseline and renderer/drop/UIA specification/evidence. R0-08
  still lacks native hook/message-loop/hit-test/lifecycle/latency acceptance.
- R0-09 depends on accepted recovery and UI/native feasibility, while R0-10
  cannot choose the backend/host/recovery ADRs without R0-04 through R0-09 data.
- R1-01 native ports and R1-03 native/persistence integration remain partial.
  R1-04 is blocked by R0-06/R0-10 acceptance; R1-05 then depends on R0-09,
  R1-02 and R1-04; R1-06 awaits those implementations and fresh parity evidence.
  P2 onward is not made ready by historical C# DONE cards.

Root owns board/index/changelog updates. No task meets DONE merely because
source exists or a unit suite passes; merge, records and full acceptance remain
required. The next feasible handoffs are the concrete icon/reader corrections,
sole final QA after source freeze, and prerequisite native evidence/spec review.
