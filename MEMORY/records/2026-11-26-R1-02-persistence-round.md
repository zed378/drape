# R1-02: one-shot temporary lifecycle continuation

Date: 2026-11-26. Role: shell-engineer-windows (`persistence_round`). Full task
status remains WIP. The owner requested parallel implementation with a maximum
of 20 turns per agent session. Root owns the shared board/index/changelog.

## Scope and authority

The architect approved a pure lifecycle seam in the existing
`crates/drape-shell-windows/src/config_publication.rs` before implementation.
This implements the reviewed [R1-02 native adapter specification](../specs/R1-02-durable-config.md),
especially “Bounded observations and temporary output,” and the existing Core
`FileSystem` write/sync/commit contract. It changes no Core interface or native
adapter decision. Existing dirty changes remain preserved; no commit is made.

References: [data model](../../docs/ARCHITECTURE/02-DATA-MODEL.md),
[system architecture](../../docs/ARCHITECTURE/00-SYSTEM-ARCHITECTURE.md),
[Rust migration](../../docs/ARCHITECTURE/03-RUST-MIGRATION.md),
[Windows integration](../../docs/PLATFORM/00-WINDOWS-INTEGRATION.md),
[security](../../docs/SECURITY/00-SECURITY-AND-PRIVACY.md),
[coding standards](../../docs/ENGINEERING/00-CODING-STANDARDS.md),
[testing strategy](../../docs/TESTING/00-TESTING-STRATEGY.md), ADR-029/030/031,
and the [previous publication gate handoff](./2026-11-26-R1-02-publication-continuation.md).
Graph tools are unavailable; bounded RTK source/document reads are the fallback.

## Implementation

`TemporaryLifecycle` follows Empty, Written, Synced, Consumed, Poisoned and
Indeterminate. One complete write is allowed. Repeated writes invalidate Written
or Synced data; terminal poison/consumed/uncertain states cannot reset. A borrowed
write or sync reservation marks the temporary Poisoned before handing off, so
failure, cancellation, unwinding and abandonment cannot leave eligible bytes.
Only reported complete write success enters Written. Only acknowledged flush
success after a complete write enters Synced. Reflush is allowed, but a failed
or abandoned reflush invalidates prior sync evidence.

Publication supports first-create and replacement only. Admission first requires
Synced and the same namespace's existing `PublicationGate`. A blocked gate leaves
the synced temporary unchanged and stays blocked. Successful admission reserves
the temporary as Indeterminate before the native operation can start. Settling
with the existing classifier consumes the temporary on either definitive result;
even NotCommitted cannot replay it. An unknown outcome or abandoned publication
retains both stopped states. Quarantine has no temporary and is refused here.
The operation guards are neither Clone nor Copy; no reset/cleanup API is added.

This policy trusts the future native adapter to report complete writes, actual
flush results and namespace observations truthfully. It establishes no identity,
root confinement, file ownership or durability. A native registry must retain
one lifecycle per actual temporary and validate root/writer/object/bytes before
every operation. Reconstructing a lifecycle for an existing native object is
outside this seam and unsafe; it is never reconciliation or permission to reuse
an old file. The seam is not wired into a native adapter or application.

## Tests-first evidence and handoff

The author wrote six tests before types or logic and executed no verification.
Sole QA `qa_round` ran:

```text
rtk proxy scripts/cargo-windows.cmd test -p drape-shell-windows --locked temporary_lifecycle_
```

The tests-first run exited 1 with 22 E0412/E0433 missing-type compile errors for
`TemporaryLifecycle`/`TemporaryState`. No behavioral assertion ran in RED.
Postimplementation `config_publication::tests` passed **24 tests**, including all
six new lifecycle tests. The sole QA queue then passed the locked Release build,
global format, denied-warning Clippy, **242 workspace tests**, **8 architecture
boundary tests**, and Core coverage at **93.82% lines**. Final source-hash
verification matched the frozen bytes after both mutations were restored; see
the [parallel QA record](./2026-11-26-parallel-recovery-tokens-qa.md).

New tests:

- `temporary_lifecycle_requires_complete_write_and_sync_before_publication`
- `temporary_lifecycle_failed_abandoned_and_repeated_writes_poison`
- `temporary_lifecycle_sync_requires_written_bytes_and_failure_poisoned`
- `temporary_lifecycle_publication_consumes_even_definite_failure`
- `temporary_lifecycle_unknown_or_abandoned_publication_retains_both_blocks`
- `temporary_lifecycle_quarantine_rejected_without_reserving_gate_or_temp`

Authorized behavioral mutation changed the publication eligibility guard
`if self.state != TemporaryState::Synced {` to `if false {`. The test
`temporary_lifecycle_requires_complete_write_and_sync_before_publication`
rejected it (exit 101); QA restored exact bytes in `finally` before the
integrated gates. The final source-hash check passed.

## Remaining acceptance

No actual filesystem, user file, Desktop, Explorer, registry, process, network,
native handle or icon operation occurs. Token/revision/writer registry, root
confinement, native complete-write loops and flush calls, real publication,
cleanup/pruning, process crashes, App composition and named Windows 10/11
filesystem/storage evidence remain unimplemented or unverified. DPI and monitor
evidence is not applicable to this pure policy. No power-loss guarantee, merge,
push, DONE or full R1-02 acceptance is implied.

### Handoff shell-engineer-windows to architect / QA

- Context: the existing publication classifier/gate did not enforce temporary
  complete-write/sync eligibility or prevent replay of a definitive failure.
- Done: tests-first pure one-shot lifecycle and integration with the existing
  namespace gate; no native token or Core interface change.
- Not done: native adapter wiring and the acceptance gaps listed above.
- Contract/interface changed: shell-local experimental types only.
- How to verify: focused tests, approved unsynced-admission mutation, then the
  sole sequential locked workspace gates and architecture checks.
- Risks / surprises: guards fail closed on abandonment; native code must not
  bypass the lifecycle or fabricate successful observations.
