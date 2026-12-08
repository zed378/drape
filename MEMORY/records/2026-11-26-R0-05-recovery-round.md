# R0-05 recovery-read budget handoff

Date: 2026-11-26. Role: core-engineer (`recovery_round`). Status: experimental
pure prerequisite, handed to orchestrator and sole QA; R0-05 remains WIP.

## Scope and references

The owner requested parallel continuation with no more than 20 assistant turns
per agent session. This session continued the existing R0-05 claim and edited
only `crates/drape-core/src/recovery.rs` and this record. Existing workspace
changes were preserved. No verification was run by the implementation author.

The slice follows the R0-05 draft's `NextRead` / `Write(Budget)` ordering,
process-local total elapsed bound and invariant 15. References: [R0-05 spec](../specs/R0-05-native-icon-recovery.md),
[ADR-033](../DECISIONS.md), [system architecture](../../docs/ARCHITECTURE/00-SYSTEM-ARCHITECTURE.md),
[Windows integration](../../docs/PLATFORM/00-WINDOWS-INTEGRATION.md),
[security](../../docs/SECURITY/00-SECURITY-AND-PRIVACY.md),
[Rust migration](../../docs/ARCHITECTURE/03-RUST-MIGRATION.md),
[coding standards](../../docs/ENGINEERING/00-CODING-STANDARDS.md),
[testing strategy](../../docs/TESTING/00-TESTING-STRATEGY.md), ADR-006/008/025/029/032.

## Implementation

Added `RecoveryReadBudget`, an isolated pure policy seam, with caller-supplied
limits and already-committed counters. It rejects zero transaction, authority or
attempt IDs; zero bounds; counters above their limits; and episode totals above
lifetime totals. The caller-issued attempt ID plus transaction/authority binding
and monotonically checked effect IDs correlate each budget commit and read token.

Each read request proposes checked increments to both durable counters before it
emits `WriteBudget`. Limits and the single process-local elapsed high-water mark
are checked before dispatch. Duplicate requests preserve one pending commit.
Only a matching positively confirmed commit updates in-memory counters and may
yield one non-Clone `RecoveryBudgetRead`. A late commit consumes its counters but
does not expose a read after elapsed exhaustion. Failed commits stop this gate;
indeterminate commits stop and return `FenceRequired`. Neither outcome can be
retried through this instance.

The read token has private fields and must be consumed by the matching gate's
`settle_read`; dropping it leaves the gate occupied. Mismatched/duplicate tokens
cannot settle it. Settlement only releases the local sequencing latch; the adapter
must establish positive native read completion and revalidate authority. An
indeterminate observation requires invalidation and coordinated recovery. The
handoff is not observation evidence, ownership, eligibility, or permission to
change visibility.

This seam is not connected to the existing coordination prototype. It excludes
episode creation/authorization, host waits, retry-delay policy, restore-attempt
budgets, storage, and App/Guard/CLI routing. The constructor relies on a correctly
coordinated source of counters, limits, authority and elapsed origin. Reconstructing
it from stale values or choosing a new elapsed origin would bypass the bound; a
production coordinator must own that lifecycle and reconcile uncertain writes.
No numeric production defaults were selected.

## Tests and QA

Sole QA `qa_round` first ran the tests-first filter
`recovery::read_budget_tests::recovery_read_budget_` before implementation. It
exited 1 with 61 compile errors (E0412/E0422/E0433) because the types did not yet
exist; this was compile RED, not behavioral RED.

After implementation, sole QA `qa_round` applied scoped pinned rustfmt and ran
the recovery suite with `recovery::`. It passed **28 tests**, including:

- `recovery_read_budget_commit_precedes_every_read`
- `recovery_read_budget_failed_uncertain_and_stale_replies_never_read`
- `recovery_read_budget_invalid_exhausted_and_overflow_never_write`
- `recovery_read_budget_elapsed_rollback_never_replenishes_time`
- `recovery_read_budget_duplicate_requests_preserve_pending_commit`
- `recovery_read_budget_handoff_requires_matching_consumed_settlement`

The approved mutation bypassing the elapsed/counter admission predicate was
rejected (exit 101) by
`recovery_read_budget_invalid_exhausted_and_overflow_never_write`; QA restored
the exact source bytes and recorded SHA-256
`ef91fce5c4ec8970e5106d6f4f939929be62057c4069f56deada4bb459c8b595`.
The final persisted queue then passed the locked Release build, global format,
denied-warning Clippy, all **242 workspace tests**, **8 architecture boundary
tests**, and Core coverage at **93.82% lines** (recovery module **97.81%**).
`source_hashes_match=true` confirms both implementation files match their frozen
post-format bytes after the two mutations were restored. Detailed command and
mutation evidence is in the [parallel QA record](./2026-11-26-parallel-recovery-tokens-qa.md).

## Limits and handoff

This is an unintegrated policy prerequisite, not full recovery acceptance. No
native read, durability, process identity, authenticated coordinator, fencing,
App/Guard/CLI composition, restoration, process-death behavior, or Windows 10/11
VM matrix is established. No desktop visibility, Explorer, registry or user file
was changed. Production hiding remains disabled. There is no commit, merge or
DONE claim.

### Handoff core-engineer to architect / QA / orchestrator

- Context: the recovery spec requires each restoration observation's durable
  episode and lifetime budget to commit first, subject to a process-local elapsed
  limit.
- Done: pure budget reservation, correlation, one-use read handoff, fail-closed
  commit outcomes, six tests, and this record.
- Not done: integration with `RecoveryPrototype`, persisted state/wire schema,
  episode opening, native observations, eligibility/restore attempts, adapters,
  and VM evidence.
- Contract/interface changed: experimental Core API in
  `crates/drape-core/src/recovery.rs`; no production port changed.
- How to verify: sole QA's named `recovery::read_budget_tests::*` and `recovery::tests::*`
  suite, then the sequential integration queue documented by the orchestrator.
- Risks / surprises: bounds are caller-selected probe inputs; new gate instances
  must not reset counters or elapsed origin. A passing pure test establishes no
  native evidence or production safety.
