# Parallel recovery budget and temporary lifecycle continuation

Date: 2026-11-26. Owner instruction: continue implementation in parallel with a
maximum of 20 assistant turns per agent session. Existing dirty changes and the
current branch are preserved; no commit, merge, push or DONE is implied.

## Ownership and approved scope

The same two tasks remain WIP. The orchestrator hands R0-05 from `recovery_cont`
to `recovery_round` (core-engineer), owning only
`crates/drape-core/src/recovery.rs` and its
[record](./2026-11-26-R0-05-recovery-round.md). R1-02 passes from
`persistence_cont` to `persistence_round` (shell-engineer-windows), owning only
`crates/drape-shell-windows/src/config_publication.rs` and its
[record](./2026-11-26-R1-02-persistence-round.md).
`qa_round` alone executes a sequential verification queue and owns the
[QA evidence](./2026-11-26-parallel-recovery-tokens-qa.md). Root owns shared task
and continuity files, and supplies architect review under ADR-029.

No codebase-memory-mcp graph tools are exposed in this session. The documented
bounded local-read fallback is used. No installed skill is relevant to these
Rust state-machine changes.

R0-05 draft 6 requires `NextRead` to commit episode/lifetime read consumption
before every recovery observation, with overflow, monotonic elapsed and retry
bounds checked first. The approved pure prerequisite models that ordering,
correlates transaction/authority/effect replies and never grants visibility
authority. It remains separate from the coordination prototype and unconnected
to App, Guard or native adapters. Limits are caller-supplied experimental inputs,
not selected production budgets. Missing native evidence keeps hiding disabled.

R1-02 already specifies one complete temporary write, successful synchronization
before publication, and consumption of eligibility when publication starts.
The approved shell-local prerequisite tracks those states and integrates the
existing publication admission gate. Failed or abandoned operations fail closed;
there is no reset API or replay of a consumed temporary. It supplies no native
token provenance, filesystem confinement or durability proof.

These are implementations of existing requirements under ADR-030/033; no schema,
native strategy, user consent policy or product scope changes are selected.

## Verification and review checkpoint

Tests-first RED was compile-only: the initial R0-05 filter exited 1 with 61
missing-type compile errors, and the R1-02 filter exited 1 with 22. No new
assertions ran in either RED phase. After implementation, the focused recovery
suite passed **28 tests**, and `config_publication::tests` passed **24 tests**.
Two approved load-bearing mutations were each rejected with exit 101 by their
named regression tests; the sequential QA runner restored exact source bytes in
`finally` after each mutation.

The sole sequential queue passed locked Release build, global format,
denied-warning Clippy, **242 workspace tests**, **8 architecture boundary tests**,
and Core coverage of **93.82% lines** (97.81% for `recovery.rs`). Persisted
`source_hashes_match=true` verifies both source files against the frozen
post-format bytes. Architect and QA review accept the two bounded pure seams;
the publication comment now explicitly says reconstruction for the same native
object is outside the seam and unsafe.

## Remaining acceptance

Complete protocol integration, authenticated coordination, native filesystem
operations, App/Guard composition, process-death recovery, power-loss limits and
the named Windows 10/11 VM matrix remain open. No user Desktop, Explorer, registry
or user-file operation is authorized by these pure slices.
