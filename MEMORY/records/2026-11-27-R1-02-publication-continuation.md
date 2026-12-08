# R1-02 shared quarantine admission seam

Date: 2026-11-27. Role: shell-engineer-windows (`persistence_nov27`). R1-02
remains WIP. This bounded continuation was authorized in parallel with R0-05,
with a maximum of 20 turns for the agent session. Existing dirty changes were
preserved; no commit, merge, DONE status, native operation or user-file I/O is
implied.

## Scope and decision

The existing `TemporaryRegistry` retained one `PublicationGate` for create and
replace operations, while quarantine was rejected by the temporary lifecycle.
That left a future adapter with no registry-owned admission route for a
quarantine rename, even though the R1-02 contract requires one namespace gate
to stop publication, quarantine, retry and cleanup after an unresolved result.

`TemporaryRegistry::begin_quarantine` now validates the active writer and root,
checks the retained reconciliation state, and reserves the same gate with
`PublicationKind::Quarantine`. It returns the existing non-replayable
`PublicationAttempt`, so drop or an indeterminate classifier result keeps the
namespace stopped across writer release and reacquisition. The method carries
no temporary token or byte payload: the native adapter must first establish the
current revision, source identity, root confinement and quarantine destination
collision policy. This pure seam supplies no native evidence, receipt or
filesystem guarantee.

## Tests-first evidence

Four tests were written before the production method. Sole QA ran the exact
filter `test -p drape-shell-windows --locked temporary_registry_quarantine_`
against that tests-only source and obtained exit 1 with 13 expected missing
`begin_quarantine` compile errors; no assertion ran. The test helper shadow was
also corrected before implementation (`first` and `foreign` registries).

Named tests:

- `temporary_registry_quarantine_uncertainty_blocks_all_temporary_mutation`
- `temporary_registry_unresolved_save_blocks_quarantine`
- `temporary_registry_quarantine_validates_writer_before_namespace`
- `temporary_registry_quarantine_definitive_results_reopen_shared_admission`

The tests cover abandoned and indeterminate quarantine attempts, unresolved
create/replace attempts, stale/foreign/wrong-root writers, stopped admission
after reacquisition, and definitive quarantine outcomes reopening the same
gate. Focused GREEN, mutation and integrated gates remain with the sole QA
queue. This author ran no build, test, format or clippy command.

## Handoff

- Done: tests-first shared quarantine admission and the shell-local registry
  method; writer/root validation precedes gate mutation.
- Not done: native revision and confinement proof, quarantine rename, Windows
  filesystem adapter, durability/cleanup receipts, App wiring and Windows
  10/11 evidence.
- Contract/interface changed: experimental API in
  `crates/drape-shell-windows/src/config_publication.rs` only; no Core port,
  manifest or schema change.
- How to verify: QA runs `temporary_registry_quarantine_`, then the complete
  publication suite, a mutation bypassing the shared gate with exact source
  restoration, and the sequential locked workspace gates.
- Risks: this method does not authorize a native rename; calling it without
  the adapter's separately validated revision/confinement evidence would be an
  invalid binding. The retained gate intentionally has no reset or cleanup
  path until reconciliation.
