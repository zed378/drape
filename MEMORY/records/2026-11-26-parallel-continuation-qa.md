# Parallel continuation QA checkpoint - 2026-11-26

Role: qa, sole sequential verification owner under ADR-029; bounded 20-action session.

## Executed evidence

- `rtk proxy scripts/cargo-windows.cmd test --workspace --locked`: PASS before prototype/path-key integration, 181 tests. This baseline is not evidence for subsequently added source.
- `rtk proxy scripts/cargo-windows.cmd test -p drape-core --locked recovery::tests`: executed RED after tests were authored and before implementation append; exit 1, 132 E0412/E0422/E0433 errors for missing prototype types. Author notified. This is compile-red evidence, not a passing behavior test.
- `rtk proxy scripts/cargo-windows.cmd test -p drape-shell-windows --locked path_keys::tests`: PASS, 9 tests. Names: `literal_keys_are_deterministic_and_versioned`, `case_and_unicode_normalization_are_not_guessed`, `stored_environment_syntax_is_literal`, `roots_separators_and_extended_prefixes_are_preserved`, `unpaired_surrogates_are_distinct_from_replacement_characters`, `fixed_width_encoding_cannot_confuse_code_unit_boundaries`, `empty_and_embedded_nul_paths_are_rejected`, `path_work_is_bounded_in_utf16_units`, `missing_network_and_cloud_literals_need_no_lookup`.

## Review and environment

Testing strategy, task conventions, wrapper, boundary script, draft recovery dispatch/acquisition tables, native persistence contract and both completed implementation slices inspected. Path keys use bounded injective UTF-16 literal encoding; no file lookup, normalization, hydration or mutation. The recovery kernel has explicit one-effect correlation, authority outcomes, read-only rejection, retained succession evidence and terminal cleanup; no visibility effect is defined. QA accepts the tested coordination/path-key subsets for partial REVIEW, with the limits below. This does not accept the complete recovery specification or a production recovery interface.

Host reports Microsoft Windows NT 10.0.26300.0. DPI, monitor count, filesystem/storage and Windows release edition were not measured. No desktop operation, Explorer action or icon-visibility operation was executed. Debug compilation warned that incremental-cache hard links failed and used copies; that environmental warning is retained.

## Bounded-session continuity

The first bounded QA session handed over focused recovery process 80354; the next session polled it to successful exit (11 tests before the final architect correction). After final source freeze and scoped pinned rustfmt, the focused recovery suite passed 12 tests, including `acquisition_none_never_reuses_retained_authority`. A single sequential runner executed two temporary mutations with exact-byte restoration, then the final gates below. No full native adapter acceptance, UI or Windows 10/11 VM matrix is claimed. Neither task is DONE; no commit, merge or push occurred.

### Second bounded QA session

Both load-bearing mutations were executed and rejected by the expected named tests. Removing snapshot authority replacement made `acquisition_none_never_reuses_retained_authority` fail because `WriteRestorePending` appeared where `AcquireSnapshot` was required. Disabling the NUL guard made `empty_and_embedded_nul_paths_are_rejected` fail because an embedded-NUL literal received a key. Both commands exited 101. Each file was restored exactly and its SHA256 checked in a `finally` block before proceeding. These mutation failures are expected evidence, not unresolved defects.

The sequential verification runner was process session **36997**, launched as `rtk proxy python .tmp-continuation-qa.py`. The third bounded QA session confirmed its successful exit (0). The runner captured stage results in `.tmp-continuation-qa-results.json`. The orchestrator may now remove the two temporary QA helper files; all their acceptance evidence is preserved below. No source mutation remains active.

## Final verification

All commands below used the pinned project Cargo/MSVC wrapper and the frozen, restored implementation source. The author considered a structural reorder after Clippy had completed; its attempted command failed parsing before any write, so the source and these gate results were unchanged.

| Gate | Result |
|---|---|
| `scripts/cargo-windows.cmd build --workspace --release --locked` | PASS, exit 0, 166.31 seconds including wrapper |
| `scripts/cargo-windows.cmd fmt --all -- --check` | PASS, exit 0, 6.00 seconds |
| `scripts/cargo-windows.cmd clippy --workspace --all-targets --locked -- -D warnings` | PASS, exit 0, 54.27 seconds; environmental incremental-cache hardlink/copy warnings remain visible |
| `scripts/cargo-windows.cmd test --workspace --locked` | PASS, exit 0, 41.72 seconds, **202 tests**; subsequent inventory-only `-- --list` independently counted 202 `: test` entries without rerunning successful tests |
| `python scripts/check-rust-boundaries.py` | PASS, **8** tests, 186.603 seconds; prior board counts of seven do not describe this current suite |
| `scripts/cargo-windows.cmd llvm-cov -p drape-core --locked --summary-only` | PASS, exit 0; Core LLVM line coverage **91.65% (1,394/1,521)**, above 80%; recovery module **95.74% (539/563)**. LLVM region coverage is a distinct metric: Core 88.84% |

Boundary tests: `test_actual_workspace_and_guard_dependency_boundaries`, `test_core_and_ui_forbid_unsafe_and_platform_access`, `test_fake_adapters_are_rejected_as_a_production_dependency`, `test_forbidden_core_ui_dependency_mutation_is_rejected`, `test_guard_ui_dependency_mutation_is_rejected`, `test_infrastructure_shell_build_dependency_mutation_is_rejected`, `test_native_binding_dependency_is_rejected_in_shared_crates`, and `test_shared_ui_shell_dev_dependency_mutation_is_rejected`.

Recovery focused names: `owner_death_during_live_request_recovery`, `mediation_without_succession_never_takes_over`, `fence_authority_outcome_matrix`, `rejected_record_write_prohibition_all_events`, `rejected_record_identity_precedes_live_owner_control`, `superseded_acquisition_purpose_matrix`, `safe_terminal_after_cleanup_failure_all_events`, `safe_disarm_precedes_release_and_rearm_stays_disabled`, `stale_replies_and_duplicate_restore_preserve_pending_effect`, `acquisition_is_bounded_and_never_writes_without_authority`, `acquisition_none_never_reuses_retained_authority`, and `transition_matrix_coordination_subset_all_pairs_is_deterministic`.

## Acceptance limits

The matrix exercises the implemented coordination subset, not all states/invariants of the full draft protocol. Parsed record validation, authenticated IPC, complete bindings, budgets, retry episodes, real host/visibility operations, native filesystem confinement/publication/quarantine and App/Guard integration remain pending. Literal keys preserve separate aliases conservatively and must be shared through later App composition. No VM, Windows 10, real termination, desktop restoration, power-loss or filesystem durability result is inferred from these tests. Production icon mutation remains disabled.

Final process state: runner 36997 and inventory process 62624 both exited 0; no QA process remains active. Final source hashes still equal the pre-mutation restored hashes. The helper files are left to the orchestrator for removal after continuity/index updates.
