# R1-02 publication admission continuation

Date: 2026-11-26. Role: shell-engineer-windows (`persistence_cont`). Status:
bounded implementation frozen for independent architect/QA review; full native
filesystem adapter and R1-02 acceptance remain pending.

## Authority and scope

The owner requested parallel implementation continuation with a maximum of 20
turns per agent session. The orchestrator handed off the existing R1-02 claim and,
acting as architect, approved a shell-local admission policy before its
implementation. This session edits only `config_publication.rs` and this record.
Existing uncommitted work is preserved. No Core port or manifest is changed.

References: [R1-02 spec](../specs/R1-02-durable-config.md),
[prior outcome classifier](./2026-11-26-R1-02-publication-classifier.md),
[data model](../../docs/ARCHITECTURE/02-DATA-MODEL.md),
[system architecture](../../docs/ARCHITECTURE/00-SYSTEM-ARCHITECTURE.md),
[migration](../../docs/ARCHITECTURE/03-RUST-MIGRATION.md),
[Windows integration](../../docs/PLATFORM/00-WINDOWS-INTEGRATION.md),
[security](../../docs/SECURITY/00-SECURITY-AND-PRIVACY.md),
[coding standards](../../docs/ENGINEERING/00-CODING-STANDARDS.md),
[testing](../../docs/TESTING/00-TESTING-STRATEGY.md), ADR-029/030/031.
Graph tools were unavailable; discovery used bounded local reads.

## Implementation

`PublicationGate` supplies a pure admission seam for the specified rule that an
indeterminate operation stops automatic mutation. `begin` marks its namespace
unresolved before returning a single consuming, exclusive-borrowed
`PublicationAttempt`. `finish` applies the existing classifier: definite committed
or unchanged outcomes reopen admission; indeterminate outcomes retain the block.
Dropping an unfinished attempt never reopens admission. Neither gate nor attempt
implements Clone or Copy, and there is no reset or reconciliation API.

The future native adapter must retain one gate for a confined namespace and honor
it across publication, quarantine, retries, temporary cleanup and pruning. A new
independent gate cannot reconcile another gate's unresolved namespace. This
policy stores no native evidence, poisons no native token registry, performs no
I/O and cannot enforce access by an adapter that bypasses it. Reopened admission
does not establish durability, authorize pruning or supersede token/revision
eligibility. Native acknowledged success remains immutable via the existing
classifier, including when later observations fail.

## Tests and evidence

Four tests were written before the new types. Sole sequential QA `qa_cont`
executed
`rtk proxy scripts/cargo-windows.cmd test -p drape-shell-windows --locked config_publication::tests::publication_gate_`
and reported compile RED, exit 1, exactly five E0433 missing `PublicationGate`
errors. This is not behavioral RED or a passing test claim. The author then
implemented the approved policy and froze the source for QA.

New tests:

- `publication_gate_indeterminate_blocks_every_publication_kind`
- `publication_gate_unresolved_attempt_cannot_reopen_admission`
- `publication_gate_definitive_result_reopens_without_claiming_durability`
- `publication_gate_keeps_native_failure_policy_and_instance_state`

QA applied scoped pinned rustfmt and ran the focused suite: **18 tests passed**,
exit 0. The authorized mutation set the gate assignment to `false`; it exited
101 and failed the named test
`config_publication::tests::publication_gate_indeterminate_blocks_every_publication_kind`.
Its `finally` restoration completed before Release admission. Architect and
independent QA source review accept this bounded slice. The [QA record](./2026-11-26-parallel-protocol-publication-qa.md)
contains integrated gates. Root owns evidence integration after this handoff.

Exact mutation:

```rust
// Was:
self.gate.reconciliation_required = decision == PublicationDecision::Indeterminate;
// Mutated to:
self.gate.reconciliation_required = false;
```

The named regression rejected it; exact bytes were restored before final gates.

## Limits and handoff

No native call, process, registry, icon visibility, user file, Desktop or Explorer
operation occurs. No native filesystem confinement, backup/replace/quarantine
behavior, token poisoning, writer exclusion, power-loss durability or supported
Windows 10/11 matrix is established. The policy has no display interaction;
DPI and monitor evidence is not applicable to these pure tests. Native adapter
acceptance still requires named Windows builds, filesystem and storage evidence.
No commit, merge, push, DONE or full R1-02 completion is implied.

### Handoff shell-engineer-windows to architect / QA

- Context: a classified indeterminate outcome must prevent a future adapter from
  automatically admitting another mutation.
- Done: one blocked-until-settled admission policy, consuming borrowed attempt,
  four tests written first and this record.
- Not done: native adapter integration, token registry, evidence retention,
  reconciliation and native matrix.
- Contract/interface changed: shell-local experimental API only; no Core change.
- How to verify: focused `config_publication::tests`, named gate mutation and the
  [completed sole sequential QA queue](./2026-11-26-parallel-protocol-publication-qa.md).
- Risks / surprises: a caller bypassing/replacing the namespace gate bypasses
  this policy; native integration must prove all mutation paths honor it.
