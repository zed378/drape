# R1-02 publication outcome policy slice

Date: 2026-11-26. Role: shell-engineer-windows. Status: source checkpoint for
independent architect/QA review, not full native adapter acceptance.

## Authority and scope

The owner requested parallel implementation with at most 20 turns per agent
session. The orchestrator explicitly handed off the existing `windows_persistence`
claim and approved the bounded API as architect before source changes.
The implementation owns only `config_publication.rs`, its additive shell export,
and this record. Existing local work, including `path_keys`, is preserved.

References: [R1-02 spec](../specs/R1-02-durable-config.md),
[data model](../../docs/ARCHITECTURE/02-DATA-MODEL.md),
[system architecture](../../docs/ARCHITECTURE/00-SYSTEM-ARCHITECTURE.md),
[migration](../../docs/ARCHITECTURE/03-RUST-MIGRATION.md),
[Windows integration](../../docs/PLATFORM/00-WINDOWS-INTEGRATION.md),
[security](../../docs/SECURITY/00-SECURITY-AND-PRIVACY.md),
[coding standards](../../docs/ENGINEERING/00-CODING-STANDARDS.md),
[testing](../../docs/TESTING/00-TESTING-STRATEGY.md), ADR-029/030/031.
Graph tools were unavailable; scoped local reads supplied code discovery.

## Implemented

`crates/drape-shell-windows/src/config_publication.rs` classifies independently
supplied publication observations. It issues no native call, performs no I/O,
manufactures no filesystem receipt and implements no production `FileSystem`.
Identity and exact-byte observations are separate. Definitive absence is not
access failure. Existing managed entries must remain unchanged; contradictory
or insufficient evidence is indeterminate unless native success establishes
publication. First-create and quarantine collisions require affirmative proof
that preexisting destinations remain unchanged.

Pre-mutation provenance and partial backup preparation are distinct stages.
Replacement uses only the selected NULL native backup argument: 1175 requires
unchanged original bindings; 1176 and 1177 stay indeterminate. The unselected
non-NULL argument is intentionally omitted. Interrupted publication is retained
as indeterminate; quarantine permits independently verified source/target
settlement per the specification. Acknowledged native success is immutable
despite later receipt, observation, flush, cleanup or release failure.

The adapter must retain evidence and stop mutation after Indeterminate. This
policy module provides no token poisoning, retry engine, native verification,
confinement, publication, cleanup, durability or App wiring itself. Public shell
types are experimental adapter policy, not a new Core port or capability.

## Tests and handoff

Eleven initial tests were authored before implementation. The sole QA owner executed
the focused command and confirmed compile-RED: exit 1, 157 unresolved
type/function errors, then explicitly authorized implementation append. No
GREEN, formatting or native result is claimed by this implementation record.
QA owns all verification commands under ADR-029.
A twelfth regression test was added during author review to reject logically
impossible combinations across independently supplied binding/provenance proofs.

### Bounded follow-up session

Architect review identified an additional contradiction: definitive current-source
absence plus the exact source object at quarantine inferred a move even when
supplied provenance claimed no adapter mutation or an unchanged quarantine
destination. The author also found that a later absent quarantine destination
was incorrectly sufficient for unchanged-state inference without affirmative
proof of its preoperation baseline. The architect approved both narrow fixes.

Two regressions were written before changing policy. Sole QA `qa_final` executed
`scripts/cargo-windows.cmd test -p drape-shell-windows --locked config_publication::tests::quarantine_`:
behavioral RED, exit 1, one existing contrast passed and both new tests failed.
`quarantine_moved_evidence_rejects_unchanged_destination_and_no_mutation_proofs`
returned Committed instead of Indeterminate;
`quarantine_missing_destination_does_not_establish_unchanged_baseline`
returned NotCommitted instead of Indeterminate. The author then added the
cross-field contradiction guard and required affirmative unchanged-destination
proof for both absent and preexisting-collision quarantine targets. Native
success remains immutable. Source was frozen for independent GREEN and final
gates; this follow-up itself claims no passing result. Fourteen focused tests
now exist. No further mixed-field false-certainty route was identified by source
inspection; this does not replace the pending exhaustive/native verification.

Follow-up session action count: 12 tool turns including final handoff, within
the requested maximum of 20. No verification command was run by the author.

Focused command: `scripts/cargo-windows.cmd test -p drape-shell-windows --locked config_publication::tests`.

Named tests:

- `native_success_cannot_be_reversed_by_later_observation_failure`
- `error_code_without_namespace_proof_is_always_indeterminate`
- `replace_1175_requires_original_names_identity_bytes_and_preserved_entries`
- `null_backup_1176_and_1177_never_claim_unchanged_or_committed`
- `generic_publication_failure_can_only_be_resolved_by_complete_evidence`
- `replacement_inferred_success_requires_verified_exclusive_previous_backup`
- `exact_bytes_and_identity_are_separate_required_observations`
- `not_started_and_partial_backup_preparation_have_distinct_proofs`
- `quarantine_requires_both_source_absence_and_exact_moved_object`
- `quarantine_moved_evidence_rejects_unchanged_destination_and_no_mutation_proofs`
- `quarantine_missing_destination_does_not_establish_unchanged_baseline`
- `contradictory_observations_never_infer_a_result_after_failure`
- `interrupted_publication_is_not_replayed_or_inferred_from_later_state`
- `independently_supplied_proofs_must_not_describe_impossible_bindings`

Suggested mutation: remove 1176 from the special replacement-error branch;
`null_backup_1176_and_1177_never_claim_unchanged_or_committed` must reject it.
After scoped rustfmt, request focused GREEN, then locked workspace gates and
boundary checks in the sole sequential QA queue.

## Not tested and not determined

Injected classifications prove no Windows intermediate state. No native API,
filesystem, storage, Windows build, DPI, monitor, crash, power-loss or desktop
test was run by the implementation agent. No user file, registry, Explorer,
icon visibility or process operation was performed. Native confinement,
exclusive writer tokens, stable verification, publication, quarantine,
filesystem recoverability and Windows 10/11 evidence remain pending. No commit,
merge, push, DONE status or full R1-02 completion is implied.
