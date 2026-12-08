# R0-05: definite suspension-write failure and durable recovery handoff

Date: 2026-11-26. Owner: core-engineer (`recovery_cont`). Status: partial
implementation, frozen for independent QA and architect review; full task WIP.

## Scope and specification

The owner requested parallel implementation with a maximum of 20 turns per agent
session. This session continues only the experimental pure coordination kernel
under ADR-033. The existing dirty workspace is preserved; no commit or merge is
implied. Root orchestrator owns the shared task board, index and changelog.

References: [recovery draft](../specs/R0-05-native-icon-recovery.md), especially
`Write(RestorePending)` failure routing and invariants 4, 16 and 17;
[decisions](../DECISIONS.md), ADR-032/033;
[architecture](../../docs/ARCHITECTURE/00-SYSTEM-ARCHITECTURE.md);
[migration](../../docs/ARCHITECTURE/03-RUST-MIGRATION.md);
[Windows integration](../../docs/PLATFORM/00-WINDOWS-INTEGRATION.md);
[security](../../docs/SECURITY/00-SECURITY-AND-PRIVACY.md);
[coding standards](../../docs/ENGINEERING/00-CODING-STANDARDS.md); and
[testing strategy](../../docs/TESTING/00-TESTING-STRATEGY.md).

## Change and evidence

A definitely failed `RestorePending` write previously always stopped recovery.
The specification permits continuing when an earlier valid durable recovery
record remains. The kernel now remembers that evidence only from a settled,
identity-validated coordinated snapshot with current local authority and an
unfinished supported phase or `Superseded`, or a matching successful suspension
commit. Snapshot replacement, fencing and authority loss clear the evidence;
rejected/absent snapshots cannot inherit it. An indeterminate write still fences.

The existing `ReadyForRecovery` result remains an abstract downstream handoff,
never proof of visibility or permission to issue a command. Fresh ownership,
host/observation, settlement and durable retry-budget checks remain mandatory in
the unimplemented downstream machine. Host-wait and visible-only restrictions
remain latched. No native operation, capability, production port or wiring changes.

Sole QA runner `qa_cont` ran the tests-first focused command
`scripts/cargo-windows.cmd test -p drape-core --locked recovery::tests` before the
correction: exit 1, 18 passed and exactly two behavioral failures:

- `definite_suspension_failure_retains_prior_durable_recovery_handoff`
- `failed_suspension_handoff_preserves_host_wait_and_refreshes_fenced_evidence`

Both expected `ReadyForRecovery` but received `Pending`. Negative contrasts for
absent prior records and indeterminate writes passed in that run. The existing
duplicate-write-failure test now uses `Absent`, preserving its original
Pending/retry objective; the new phase matrix covers Active failure semantics.
Additional tests cover a successful new suspension commit and rejected fence
snapshots after authority loss. The implementation author ran no verification.
Post-change sole-QA focused command passed: **22 recovery tests**, exit 0.
The approved durable-record guard mutation was rejected with exit 101 by
`recovery::tests::definite_suspension_failure_retains_prior_durable_recovery_handoff`;
the runner restored exact original bytes in its `finally` block. Architect and
independent QA source review accept this bounded correction. Integrated results
are recorded in the [QA record](./2026-11-26-parallel-protocol-publication-qa.md).
Root owns these evidence updates after the implementation-session handoff.

## Handoff and limits

QA may apply pinned scoped rustfmt to `crates/drape-core/src/recovery.rs`, then run
the recovery suite and final workspace gates. A proposed load-bearing mutation
changes the sole `if self.prior_durable_recovery =>` reply guard to `if false =>`;
the two named RED tests must reject it. Restore exact bytes before final gates.

No actual desktop visibility, native authoritative read, App/Guard/CLI wiring,
process death, IPC authentication, durable filesystem operation, retry-budget
implementation or Windows build/DPI/monitor matrix is established. Full draft-6
acceptance and native evidence remain pending. No DONE, merge or release claim.
