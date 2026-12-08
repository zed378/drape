# Parallel R0-05 / R1-02 continuation QA

Date: 2026-11-27. Sole sequential QA session; no native desktop, Explorer,
registry or user-config operation. No commit or merge.

## Tests-first evidence

R0-05 tests-only RED used:

```text
rtk proxy scripts/cargo-windows.cmd test -p drape-core --locked uncertain_cleanup_release
```

Exit 101 as expected. Both
`uncertain_cleanup_release_reacquires_before_retry` and
`uncertain_cleanup_release_rejects_retained_epoch_and_exhausted_acquisition`
observed `ReleaseAuthority` where `AcquireSnapshot` was required. The author
then implemented revocation of the old authority after indeterminate or
malformed release completion, preserving terminal Safe and disarm state.

R1-02 tests-only compile RED used:

```text
rtk proxy scripts/cargo-windows.cmd test -p drape-shell-windows --locked temporary_registry_quarantine_
```

Exit 1 as expected: the tests referenced the not-yet-implemented
`TemporaryRegistry::begin_quarantine`; 13 compile errors, no assertions ran.
After implementation, the adapter-local reservation uses the same namespace
gate as publication and validates writer/root provenance before gate admission.

## Focused GREEN and behavioral mutations

R0-05 focused command passed both tests above. A mutation retaining the old
authority after uncertain release was rejected by both tests (exit 1). The full
`recovery.rs` bytes were backed up before mutation and restored in `finally`;
SHA-256 before mutation, backup and after restoration matched:

```text
0489815884b55c97da0a633bbea12927c3b329771f13429d5d465c1df316fc30
```

R1-02 focused command passed these three tests:

- `temporary_registry_quarantine_validates_writer_before_namespace`
- `temporary_registry_quarantine_uncertainty_blocks_all_temporary_mutation`
- `temporary_registry_quarantine_definitive_results_reopen_shared_admission`

A mutation that bypassed the retained shared gate was rejected by
`temporary_registry_quarantine_uncertainty_blocks_all_temporary_mutation`
(exit 1; expected `ReconciliationRequired`, got `None`). The full
`config_publication.rs` bytes were backed up before mutation and restored;
SHA-256 before mutation, backup and after restoration matched:

```text
5d9e4712668dd786815a00ec3d3792d51cf2f67c89f5f20049dfc55d17342886
```

## Integrated checks and handoff

The following sequential Release build passed:

```text
rtk proxy scripts/cargo-windows.cmd build --workspace --release --locked
```

`rtk proxy scripts/cargo-windows.cmd fmt --all -- --check` then failed on one
formatting difference in `recovery.rs` around the combined `State::Fence` /
`State::Acquire` match arm at line 2399. Root stopped the integrated queue and
handed the correction to the recovery owner in a fresh bounded session. Clippy,
workspace tests, Core coverage and architecture boundaries were not run in this
session; do not treat the focused tests or Release build as complete integrated
acceptance. After the source freeze, a fresh sole QA session must rerun the
required sequential gates.

The Release build was started twice due to an output/session-handle oversight;
the second command waited on Cargo's build lock and completed successfully after
the first process finished. No other QA gate overlapped it. This operational
error is recorded so the later QA queue has a clear chronology.

R0-05 and R1-02 remain WIP. Pure recovery policy and shell-local quarantine
admission tests do not prove native Guard coordination, actual filesystem
identity/confinement/durability, App wiring, process-death recovery, or the
Windows 10/11 manual matrix. No acceptance item is waived.
