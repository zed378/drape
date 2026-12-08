# R0-05: coordination and durable read-budget integration

Date: 2026-11-26. Role: core-engineer (`recovery_next`), handoff from
`recovery_round`. R0-05 remains WIP. Owner requested parallel continuation with
at most 20 assistant turns per agent session. Existing dirty changes preserved;
no commit, merge, push or DONE is implied.

## Scope and approval

Only `crates/drape-core/src/recovery.rs` and this new record are owned here.
Root supplies architect review under ADR-029 and approved this bounded pure
sequencing integration under ADR-033 before implementation. No production port,
schema, native strategy, default retry parameter or capability changes.

References: [R0-05 draft 6](../specs/R0-05-native-icon-recovery.md),
[ADR-006/008/025/029/032/033](../DECISIONS.md),
[system architecture](../../docs/ARCHITECTURE/00-SYSTEM-ARCHITECTURE.md),
[migration](../../docs/ARCHITECTURE/03-RUST-MIGRATION.md),
[Windows integration](../../docs/PLATFORM/00-WINDOWS-INTEGRATION.md),
[security](../../docs/SECURITY/00-SECURITY-AND-PRIVACY.md),
[coding standards](../../docs/ENGINEERING/00-CODING-STANDARDS.md),
[testing strategy](../../docs/TESTING/00-TESTING-STRATEGY.md), and the
[previous budget record](./2026-11-26-R0-05-recovery-round.md).
Graph tools were unavailable; bounded RTK reads were used.

## Implementation

`RecoveryPrototype::into_budgeted_reads` consumes a settled ReadyForRecovery
handoff, derives the transaction and authority epoch, and rejects host-wait,
missing authority, write prohibition, pending coordination work and terminal
Safe. It constructs `BudgetedRecovery`, which privately owns both the existing
kernel and the existing budget gate; there is no duplicated budget algorithm or
gate extraction/reset API. Supersession's visible-only marker is retained.

Each read still requires the existing durable budget increment and correlated
positive commit. Duplicate Restore, stale replies and unrelated succession events
preserve pending budget work. Start cannot replace an outstanding budget operation.
Every supplied elapsed value advances the same high-water mark, including events
that otherwise have no effects.

Relevant host, authority, supersession and bound succession interruptions while a
budget write or read is outstanding irreversibly invalidate the gate and issue
FenceSnapshot. They preserve classified evidence before fencing and never construct
an ordinary suspension write while displaced budget work remains unsettled.
Uncertain budget commits route through authority-loss fencing; definite failure
stops the gate. A later successful reconciliation cannot replenish this instance.

## Tests-first handoff

Six tests were written before implementation. Sole QA `qa_next` ran
`budget_integration_` in drape-core: exit 1 with four E0412/E0599 missing-API
compile errors; no assertions ran. The author ran no verification commands.

New tests:

- `budget_integration_requires_settled_ready_authority_and_host`
- `budget_integration_commit_precedes_read_and_duplicate_restore_keeps_it`
- `budget_integration_losses_fence_pending_write_and_read`
- `budget_integration_uncertain_budget_fences_failed_budget_stops`
- `budget_integration_elapsed_and_invalidations_never_replenish_gate`
- `budget_integration_unrelated_succession_does_not_cancel_pending_commit`

Proposed load-bearing mutation: bypass `if busy && interruption` with `if false`
and run `budget_integration_losses_fence_pending_write_and_read`; HostLost would
otherwise yield an ordinary write rather than FenceSnapshot. Only sole QA may
execute the mutation, restoring exact source bytes in finally. GREEN, format,
integrated workspace gates, architecture boundaries and coverage are pending QA
at author handoff and must not be represented as passes here.

## Limits

This integrates experimental pure seams only. The copyable original kernel and
caller-supplied durable counters still permit reconstruction outside this wrapper;
neither is authenticated native provenance. The actual coordinator must enforce
one lifecycle, unique bindings, true durable counters and the original elapsed
origin. This instance stops permanently after invalidation, rather than inventing
episode/retry reconciliation. Host-wait scheduling, explicit episodes, observation
classification, attempt budgets, visibility eligibility/commands, wire validation,
IPC, native ownership/durability, Guard/App/CLI routing and Windows VM evidence
remain open. No desktop visibility, Explorer, registry or user file is changed.

### Handoff core-engineer to architect / QA / orchestrator

- Context: prior coordination and read-budget gates were disconnected.
- Done: joined ownership/sequencing, interruption fencing, six tests, this record.
- Not done: production/native integration and acceptance listed above.
- Contract/interface changed: experimental Core API only; architect approved.
- How to verify: sole QA runs `budget_integration_`, then `recovery::` and the
  sequential locked gates; proposed mutation above.
- Risks / surprises: wrapper admission does not authenticate caller counter
  provenance or eliminate copies made before consuming the original prototype.

## Subsequent QA checkpoint

After the author session ended at 20/20 turns, the sole QA queue passed all 34
recovery tests, including the six named integration regressions. The approved
fencing mutation was rejected by
`budget_integration_losses_fence_pending_write_and_read` with exit 101 and exact
source bytes restored. Integrated tests passed 254 workspace tests; Core line
coverage is 94.39%, and recovery is 97.92%. Final corrected environment checks
and detailed limitations belong to the [QA record](./2026-11-26-parallel-budget-binding-qa.md).
This checkpoint was appended by the orchestrator, not executed by the author.
