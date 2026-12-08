# Parallel protocol and publication continuation

Date: 2026-11-26. Owner instruction: continue implementation in parallel, with at
most 20 turns per agent session. Roles and shared-workspace ownership follow
AGENTS.md, CLAUDE.md and ADR-029. Existing uncommitted work is preserved.

## Claims and scope

The same two tasks remain WIP. `recovery_cont` takes the R0-05 handoff from
`recovery_next` and owns only `crates/drape-core/src/recovery.rs` plus its
[new record](./2026-11-26-R0-05-protocol-continuation.md).
`persistence_cont` takes the R1-02 handoff from `persistence_next` and owns only
`crates/drape-shell-windows/src/config_publication.rs` plus its
[new record](./2026-11-26-R1-02-publication-continuation.md).
`qa_cont` alone executes the sequential validation queue and writes the
[QA record](./2026-11-26-parallel-protocol-publication-qa.md).
The orchestrator owns shared task/continuity updates and architect review.

No graph discovery tools are available in this session. Bounded source and
documentation reads use the documented fallback; no unavailable graph command
is claimed to have run. No relevant installed task skill applies to these Rust
protocol changes.

## Approved bounded work

R0-05 draft 6 explicitly allows continuing recovery after a definite
`RestorePending` write failure when earlier valid durable recovery authority
exists. The prototype currently suspends unconditionally on that failure.
The approved correction tracks only fresh coordinated supported record evidence,
clears stale evidence at fencing/authority loss, and retains visible-only and
host-wait restrictions. `ReadyForRecovery` remains a handoff to unimplemented
observation/budget/eligibility logic, never a visibility permission.

R1-02 already requires uncertainty to stop mutation. The approved shell-local
publication gate retains that stopped state across attempts whose result is
indeterminate or whose borrowed attempt is abandoned. Its consuming completion
uses the existing outcome classifier. It has no reconciliation/reset API and
does not grant durability confirmation or pruning permission. A future native
adapter must retain one gate across all mutating paths for the same namespace.

These changes implement existing requirements under ADR-030/033; they do not
select a new product action, native strategy, schema or recovery namespace.

## Verification and review checkpoint

Tests-first recovery RED completed: 20 focused tests, 18 passing and two expected
behavioral failures. The publication tests produced compile RED because the new
gate type was not implemented yet. Architect and independent QA review accept
both bounded source changes. Recovery has 22 focused passing tests; publication
has 18. Both behavioral mutations were rejected and their exact source bytes
restored.

The sole QA runner `rtk proxy python .tmp-protocol-qa.py` completed with persisted
`source_hashes_match=true`. It passed scoped rustfmt, locked Release build, global
format, denied-warning Clippy, **230 workspace tests**, **8 architecture boundary
tests** and Core coverage at **90.34% lines** (recovery module 94.29%). Exact
commands, named regressions, the environment warning and existing whitespace issue
are in the [QA evidence](./2026-11-26-parallel-protocol-publication-qa.md).

The shell author finished at 17 assistant turns; recovery handed off at about 18;
the first QA session handed off its running queue at turn 20. The orchestrator
observed that same persisted queue to completion and integrated final evidence;
no additional validation process ran.

## Remaining acceptance

The full recovery protocol, authenticated native coordination, actual filesystem
confinement/publication, native error-state observations, App/Guard composition,
process-death recovery and Windows 10/11 VM matrix remain unverified. No desktop
visibility operation is added, and production capabilities stay disabled.
No commit, merge, push or DONE status is implied by this continuation.
