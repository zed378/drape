# R0-05 recovery record

Date: 2026-12-09  
Role: core-engineer  
Scope: Pure v1 recovery-record model and structural validation in `crates/drape-core/src/recovery_record.rs`.

## What changed

Added typed identifiers, bindings, process and Guard identities, visibility observations, hide and supersession certificates, operations, retry episodes, phases, the v1 record, candidate classification, write-prohibition classification, and validation. Legacy candidates require manual restore and prohibit writes. The identifier byte cap is provisional pending measured `B_RECORD`; record integer representation and counter consistency are checked without selecting retry-policy thresholds. No parsing, I/O, OS calls, or serde were added.

## Named tests and commands

The following command passed after the initial implementation and host/epoch plus explicit-sequence validation fixes: 15 recovery-record tests passed, 0 failed.

`$env:CARGO_HOME='<repo>/.tools/cargo'; $env:RUSTUP_HOME='<repo>/.tools/rustup'; $env:PATH="$env:CARGO_HOME/bin;$env:PATH"; cmd /c "scripts\cargo-windows.cmd test -p drape-core --locked recovery_record"`

Named passing tests observed: `prepared_phase_is_valid`, `hide_pending_phase_is_valid`, `active_phase_is_valid`, `restore_pending_phase_is_valid`, `safe_phase_is_valid`, `superseded_phase_is_valid`, `absent_legacy_invalid_unsupported_precedence_is_exact`, `legacy_record_is_write_prohibited_and_requires_manual_restore`, `incomplete_claimed_v1_is_invalid_not_unsupported`, `phase_table_rejects_every_mismatched_column`, `certificate_binding_must_equal_record_binding`, `hide_certificate_requires_visible_baseline`, `certificates_and_operation_relationships_are_validated`, `retry_episode_and_integer_bounds_are_enforced`, and `identifiers_have_nonempty_byte_bounds`.

The test-first run of the named command failed to compile because the new API was absent, as expected. A later run exposed two missing invariants; those were fixed before the passing run above. After that pass, version-pair consistency, integer upper-bound classification, and baseline/original pairing were added. They have not been tested yet. `fmt -p drape-core -- --check` and `clippy -p drape-core --all-targets --locked -- -D warnings` have not been run.

## Not tested

The latest edits are unverified. No adapter parsing, measured `B_RECORD`/`B_DEPTH` limits, authenticated evidence, persistence, native behavior, or desktop interaction was tested.

## Open issues

Run the focused tests, formatting check, and Clippy on the final file. Confirm final phase/certificate coverage during review. The identifier cap remains provisional pending measured record bounds.

## Handoff core-engineer -> orchestrator / qa

- Context: v1 typed recovery-record validation is implemented in the owned Core module.
- Done: positive fixtures for all phases and named classification, phase, certificate, identifier, and retry tests.
- Not done: final verification after the last validation edits; formatting and Clippy.
- Contract/interface changed: `RecoveryRecordV1`, candidate/classification types, and `validate` in `crates/drape-core/src/recovery_record.rs`.
- How to verify: run the focused test command above, `cargo fmt -p drape-core -- --check`, and `cargo clippy -p drape-core --all-targets --locked -- -D warnings` through the repository cargo wrapper.
- Risks / surprises: identifier cap is provisional; record/counter upper bound is a representation bound, not a measured retry limit.
