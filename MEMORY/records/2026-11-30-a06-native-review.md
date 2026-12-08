# Independent source review: recovery and native config reader

Date: 2026-11-30. Agent a06_native_review (6 of 10), acting as architect/native
safety reviewer under the owner's parallel continuation. This session edits
only this record. Source, specifications and task board remain read-only.
No build, test, format, coverage, mutation or native operation was executed.
Graph tools are unavailable; bounded RTK source/document reads were used.

## Reviewed material

- [Operating instructions](../../CLAUDE.md) and [task conventions](../../TASKS/00-TASK-CONVENTIONS.md).
- [Initial architecture review](./2026-11-30-a01-architecture-review.md).
- [Recovery author handoff](./2026-11-30-a02-recovery-implementation.md),
  [recovery source](../../crates/drape-core/src/recovery.rs), and
  [draft-6 dispatch rules](../specs/R0-05-native-icon-recovery.md).
- [Reader author handoff](./2026-11-30-a03-filesystem-implementation.md),
  [native reader](../../crates/drape-shell-windows/src/config_filesystem.rs),
  its shell module registration and [Core ports](../../crates/drape-core/src/ports.rs).
- [R1-02 native decisions](../specs/R1-02-durable-config.md), particularly
  confinement, bounded observations and planned native tests.
- [Windows integration](../../docs/PLATFORM/00-WINDOWS-INTEGRATION.md),
  [security](../../docs/SECURITY/00-SECURITY-AND-PRIVACY.md),
  [data model](../../docs/ARCHITECTURE/02-DATA-MODEL.md) and
  [migration boundaries](../../docs/ARCHITECTURE/03-RUST-MIGRATION.md).

## Recovery result: ACCEPT bounded source change

`RecoveryPrototype::snapshot` retains accepted `Superseded` as `visible_only`
after rejected-record, settled/nonzero-epoch, retained-authority, same-actor
validation and succession checks, before responsible-owner mediation. The
Other/Uncertain owner branches still precede every local write/cleanup. The
later Active classification cannot assign the latch false. This matches the
approved invariant-12 correction and changes no native authority or effect.

The positive owner/purpose/reply regression and rejected/unsettled negative
regression address the intended change. The author's tests-first RED is reported
by sole QA; this reviewer did not rerun it. Behavioral GREEN and the rejected
old-placement mutation remain the sole QA queue's responsibility. This source
acceptance does not accept the full recovery draft or authorize native effects.

## Reader result: CHANGES REQUESTED before bounded acceptance

### R1: infallible allocation from observed file length

`WindowsConfigReader::read_current` initially uses
`Vec::with_capacity(before.size as usize)`, later `extend_from_slice`, then
`bytes.clone()` to retain revision bytes. Each path can allocate infallibly.
The check against a caller-supplied `NonZeroUsize` bounds logical input size but
does not establish that the requested allocation is representable/available.
For an isolated large sparse config and a large allowed bound, allocation can
panic/abort rather than return a typed filesystem failure. That is inconsistent
with fail-closed bounded admission and unsuitable for eventual persistence-worker
integration.

Requested correction: validate the conversion/capacity, use fallible reservation
before initial allocation and growth, and make the exact-byte revision copy
fallible as well. Map rejected allocation to an existing typed error, without
silently truncating input or inventing a global parser-budget decision. Add a
deterministic capacity-overflow/helper regression so QA need not exhaust actual
memory or create a huge fixture. Preserve the exact byte-limit and EOF behavior.
Root was notified for the next implementation session.

### R2: protection claims lack their native negative tests

Current tests cover literal-path refusal, pre-cancellation, missing/current
exact-limit/oversize behavior and a hardlinked current file. They do not exercise
retained ancestor/root replacement resistance, reparse leaf/ancestor refusal or
content-writer/delete sharing conflicts. The selected native contract explicitly
requires native verification of the access/sharing combination; retaining handles
and reviewing their flags alone is insufficient evidence.

Requested tests, on exclusively created synthetic fixture children only:

- An existing conflicting content-writer handle yields `Conflict` while its
  bytes remain unchanged; a later read succeeds after that handle closes.
- Root rename/delete is denied while the reader owns its handles, and succeeds
  after dropping the reader. No recursive removal or outside-root operation.
- A directory named `config.json` is refused; a supported isolated leaf-link or
  reparse fixture is refused without reading its target. If privilege or fixture
  support is unavailable, record that exact gap rather than counting a skip as
  confinement acceptance.

These tests prove only their observed local behavior. They cannot close the full
Windows 10/11/filesystem/filter-driver matrix or power-loss requirements.

### C0: compile blocker already handed to root

The first reviewed reader snapshot placed `#![allow(unsafe_code)]` after a `use`
item. Root was notified and moved the inner attribute before the first item.
A targeted reread confirms the corrected placement. Compilation remains QA's
responsibility; this reviewer claims no successful build.

## Native boundary observations and limits

The reader exposes no write, commit, quarantine, pruning or cleanup operation,
implements no mutation-capable FileSystem and enables no capability/App wiring.
Owned `std::fs::File` values retain/close handles; Win32 queries borrow those
handles synchronously with live fixed output buffers. No new FFI callback or
unwind boundary is introduced. Native opens use no-follow final-component flags,
read-only sharing, disk/type/attribute and volume checks; successful source review
does not prove their protection across all path resolution or storage behavior.
The revision records exact bytes and is deliberately not replacement authority.

The data-model `backup/` and `quarantine/` subdirectories still conflict with the
native spec's immediate-root GUID names. This review selects no layout; resolve
through the documented decision protocol before discovery/publication integration.
ADR-033 still gates native recovery. No desktop, Explorer, registry, real user
config, process control or user-file operation was exercised.

## Handoff

- Root/next reader author: address R1 and author R2 fixture regressions within
  accepted read-only scope; retain publication and capability gates.
- Sole QA: compiled RED before correction, focused GREEN, meaningful rejected
  mutation where feasible, then sequential locked workspace gates. Record exact
  named tests, environment and untested protections.
- Root: index this record and keep full R0-05/R1-02 acceptance unfinished. No
  commit, merge, push, safety waiver or DONE status follows this source review.

This agent finalizes within the 20-assistant-turn session cap.
