# R1-02 temporary registry and identity-binding continuation

Date: 2026-11-26. Role: shell-engineer-windows (`persistence_next`). R1-02
remains WIP. Owner requested parallel continuation, maximum 20 assistant turns
per agent session. Existing dirty changes are preserved; no commit is implied.

## Scope and approval

Root architect approved this bounded registry prerequisite before implementation:
integrate private instance/generation/ordinal tokens, observed root/object checks,
bounded retained expected bytes and the existing one-shot `TemporaryLifecycle`.
The registry owns one persistent `PublicationGate`, which is never reset on
writer release or reacquisition. No Core contract or manifest changes occur.
Only `crates/drape-shell-windows/src/config_publication.rs` and this record are
owned by this session. Graph tools are unavailable; bounded RTK reads were used.

References: [R1-02 spec](../specs/R1-02-durable-config.md), especially Tokens and
revisions, Bounded observations and temporary output, and Durability/worker
lifetime; [previous lifecycle record](./2026-11-26-R1-02-persistence-round.md);
ADR-029/030/031 in [decisions](../DECISIONS.md);
[data model](../../docs/ARCHITECTURE/02-DATA-MODEL.md),
[system architecture](../../docs/ARCHITECTURE/00-SYSTEM-ARCHITECTURE.md),
[Rust migration](../../docs/ARCHITECTURE/03-RUST-MIGRATION.md),
[Windows integration](../../docs/PLATFORM/00-WINDOWS-INTEGRATION.md),
[security](../../docs/SECURITY/00-SECURITY-AND-PRIVACY.md),
[coding standards](../../docs/ENGINEERING/00-CODING-STANDARDS.md), and
[testing strategy](../../docs/TESTING/00-TESTING-STRATEGY.md).

## Implementation and limitations

`TemporaryRegistry<Root, Object>` binds private non-Clone acquisition/temporary
tokens to a live `Rc` instance identity, checked monotonic writer generation and
retained entry index. Foreign registry tokens, stale/released writers, foreign
roots, changed objects and cross-generation temporaries fail before lifecycle
mutation. Each write, flush and publication admission uses these checks.

Expected bytes are copied only after caller-selected cumulative byte and entry
limits pass checked arithmetic. All old identities/bytes remain retained; there
is no removal or eviction that could erase the evidence against re-registration.
Conflicting expected write bytes poison eligible data. Existing borrowed I/O and
publication guards preserve fail-closed abandonment behavior. A stopped namespace
also blocks new registrations and I/O through a newly acquired writer. Acquiring
a local writer does not reopen the namespace or prove a native lock acquisition.

The generic root/object values are native-adapter assertions. This pure registry
cannot establish those assertions, root confinement, native file identity,
thread/worker identity, handle ownership, complete writes, exact native bytes,
flush or durability. A native adapter still must hold and validate its handles,
read exact bounded bytes before publication, and maintain this registry across
its lifetime. Reconstructing it at capacity or after uncertainty is not permitted
reconciliation. File/Revision tokens, native calls, cleanup and App composition
remain unimplemented. No production capacity default was selected.

## Tests-first and QA handoff

The author wrote six tests before logic and ran no verification. Sole QA
`qa_next` ran `test -p drape-shell-windows --locked temporary_registry_` first:
exit 1, 17 E0412/E0433 missing-type compile errors. This is compile RED only; no
behavioral assertion ran. Focused GREEN, mutation and integrated results are
pending sole QA evidence at this handoff.

Named tests:

- `temporary_registry_binds_write_sync_and_publication`
- `temporary_registry_rejects_foreign_root_object_and_stale_writer`
- `temporary_registry_checks_bounds_before_retaining_entries`
- `temporary_registry_wrong_bytes_poison_and_abandoned_io_never_publishes`
- `temporary_registry_unresolved_namespace_survives_writer_generation`
- `temporary_registry_checks_all_operations_before_lifecycle_mutation`

Proposed mutation: remove the object-identity clause from `validate_operation`;
`temporary_registry_rejects_foreign_root_object_and_stale_writer` must reject it.
QA must restore exact source bytes in finally before integration gates.

No user Desktop, Explorer, registry, native filesystem, process or user-file
operation occurred. Windows 10/11 filesystem/storage matrix and power-loss
acceptance remain open; DPI/monitor matrix is inapplicable to this pure seam.
No merge, push, DONE or full native acceptance is claimed.

### Handoff shell-engineer-windows to architect / QA

- Context: lifecycle-only state did not bind temporary operations to a retained
  registry/root/object/writer generation.
- Done: bounded token registry integrated with lifecycle/gate and six tests.
- Not done: all native provenance, confinement, revision and durability evidence.
- Contract/interface changed: shell-local experimental API only.
- How to verify: focused `temporary_registry_*`, identity mutation, sequential
  locked workspace gates and architecture checks by the sole QA executor.
- Risks / surprises: finite retained evidence intentionally fails closed at
  capacity; reconstructing the registry bypasses safety and is not a fallback.

## Subsequent QA checkpoint

The author session ended at 19/20 turns. The sole QA queue subsequently passed
all 30 publication tests, including the six named registry regressions. The
approved registry-writer provenance mutation was rejected by
`temporary_registry_rejects_foreign_root_object_and_stale_writer` with exit 101;
the runner restored exact source bytes. All 254 workspace tests passed. The
[QA record](./2026-11-26-parallel-budget-binding-qa.md) supplies final environment
corrections, integrated evidence and remaining native limitations. This checkpoint
was appended by the orchestrator, not executed by the author.
