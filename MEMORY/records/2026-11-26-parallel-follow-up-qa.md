# Parallel follow-up QA checkpoint - 2026-11-26

Role: QA, sole sequential verification owner under ADR-029. Each agent session is
limited to 20 turns. Final validation completed in the third bounded QA session;
the earlier dated checkpoints below retain their then-current results and limits.

## Tests-first evidence

- `rtk proxy scripts/cargo-windows.cmd test -p drape-core --locked recovery::tests`
  executed against the tests-first source before the fix. **Behavioral RED**, exit
  1: 16 tests, 13 passed and three new regressions failed.
  `duplicate_restore_preserves_pending_suspension_write` emitted `FenceSnapshot`
  instead of preserving the pending effect;
  `duplicate_restore_preserves_ready_recovery_handoff` emitted another
  `WriteRestorePending`; `duplicate_restore_keeps_matching_write_failure_observable`
  lost the original correlated reply and returned no Pending result.
  The positive contrast
  `recovery_losses_still_fence_pending_suspension_write` passed.
  Process session 90847 exited 1 before the author was cleared to implement.
- `rtk proxy scripts/cargo-windows.cmd test -p drape-shell-windows --locked config_publication::tests`
  executed after 11 tests were authored and before classifier types/functions.
  **Compile RED**, exit 1: 157 E0412/E0422/E0425/E0433 missing declarations;
  the tests-only unused-import warning was expected. This is not behavioral RED
  or evidence that any classifier test passed. Process session 97462 exited 1;
  the author was notified to append the implementation.

## Review and environment

Read CLAUDE.md, testing strategy, the pinned Cargo/MSVC wrapper, prior QA record,
native persistence outcome table and recovery dispatch/coordination source.
The frozen recovery edit preserves duplicate-Restore write/handoff correlation
while HostLost, AuthorityLost and ExternalChange retain their interruption paths.
Static review accepts that narrow experimental dispatch change pending GREEN and
the load-bearing mutation. Shell implementation was not yet present at this
checkpoint, so its review remains pending.

Host reports Microsoft Windows 11 Pro, version 10.0.26300, build 26300.
DPI, monitors, filesystem/storage and full Windows release matrix were not tested.
No desktop operation, native publication, icon mutation or Explorer operation ran.
No native safety, hydration, power-loss, durability or end-to-end claim follows.

## Continuity for the next sole QA session

Recovery author declared source frozen and authorized QA's scoped pinned rustfmt.
Shell author has been cleared for implementation and must declare a freeze before
any final runner starts. All processes from this session have exited: 90847,
97462 and metadata/source read 29690. No mutation ran; none remains active.

Prepared ignored helpers (not launched): `.tmp-followup-qa.py` and
`.tmp-followup-qa-config.json`. The runner formats only the two changed files with
the pinned local rustfmt, runs both focused suites, applies/restores configured
mutations byte-for-byte, then executes locked Release, format check, denied-warning
Clippy, workspace tests, eight architecture boundary tests and Core coverage.
It sets local CARGO_HOME/RUSTUP_HOME/PATH for subprocesses and records every stage
in `.tmp-followup-qa-state.json` plus `.tmp-followup-<stage>.log`.

The prepared config contains the recovery mutation only. Next QA must inspect the
completed classifier and add its approved mutation before launch; verify the
recovery target is still unique after formatting. Capture both new files and shell
lib export hashes as appropriate. Successful nonzero mutation exit also requires
the named test's `... FAILED` output, and a finally block restores the exact bytes.
Do not run parallel Cargo processes or allow implementation edits during mutation.

Suggested launch after review, source freeze and config completion:
`rtk proxy python .tmp-followup-qa.py`.
Expected successful endpoint is `ALL FOLLOW-UP QA STAGES COMPLETE` and a matching
`complete` JSON stage. If a stage fails, inspect its log before changing/retrying.

At this checkpoint no GREEN suite, mutation, formatting, full gate or coverage
result is claimed. Neither task is DONE; no commit, merge or push occurred.

## Second bounded QA session: review regressions

`qa_final` independently confirmed the root architect's quarantine contradiction
finding. Inferred moved-source evidence (`current = Absent` and the exact source
at quarantine) contradicted affirmative unchanged-destination or no-mutation
proofs, yet the classifier returned Committed. Author review found another gap:
current Previous plus destination Absent did not prove the destination remained
as it was before the operation.

The author staged both regressions before their fix. Sole QA ran
`rtk proxy scripts/cargo-windows.cmd test -p drape-shell-windows --locked config_publication::tests::quarantine_`.
Process 3860 exited 1: one existing contrast passed and both new regressions
failed as expected:

- `quarantine_moved_evidence_rejects_unchanged_destination_and_no_mutation_proofs`
  returned Committed instead of Indeterminate.
- `quarantine_missing_destination_does_not_establish_unchanged_baseline`
  returned NotCommitted instead of Indeterminate.

The author was cleared to apply the minimal correction after this behavioral
RED. Final validation is held until the corrected source is frozen and reviewed.
No native operation was performed. A separate QA-owned scratch harness was not
used as acceptance evidence: its attempted compiler launch failed environment
lookup before compilation, and the normal workspace command above superseded it.

The prepared sequential runner now has both approved mutation configurations,
hashes both changed modules plus the shell export, and explicitly sets its own
process environment so Windows subprocess compiler lookup uses the pinned local
toolchain. It remains unlaunched at this review checkpoint. Read-only process
68552 and focused test process 3860 have both exited; no mutation is active.

### Corrected-source verification and continuation

The author corrected only quarantine inferred-move contradiction rejection and
the affirmative unchanged-destination requirement. Both root architect and QA
reviewed the resulting source and accept this bounded policy implementation,
subject to the complete verification queue. Native success is checked before
contradiction handling and remains immutable Committed. This is policy review,
not native filesystem acceptance.

The sequential runner started as process session **46748**:
`rtk proxy python .tmp-followup-qa.py`. Scoped pinned rustfmt passed, both focused
GREEN commands exited 0, and both load-bearing mutations exited 101 with their
required named FAILED result:

- Removing the duplicate-Restore guard failed
  `recovery::tests::duplicate_restore_preserves_pending_suspension_write`.
- Removing replacement error 1176 from its special indeterminate branch failed
  `config_publication::tests::null_backup_1176_and_1177_never_claim_unchanged_or_committed`.

Both source files were restored byte-for-byte by `finally` blocks before Release
build admission. SHA256 values match the frozen-source stage. No mutation remains
active. The shell export is also hashed and the runner validates all three hashes
at completion.

The second bounded QA session hands off the still-running final gate queue before
its 20-turn limit. `.tmp-followup-qa-state.json` is the authoritative stage log;
`.tmp-followup-<stage>.log` contains command output. The runner is now past both
mutations, so future stages do not modify implementation source. Do not start
another Cargo process while it runs. Remaining stages are Release build, global
format check, denied-warning Clippy, workspace tests, architecture boundaries and
Core coverage; none is claimed passed until its recorded successful result.
Successful endpoint is the JSON `complete` stage with `source_hashes_match=true`.
If the process is no longer available, use the persisted state/logs and verify
completion or its failing stage before retrying anything.

## Final verification: third bounded QA session

`qa_completion` observed the existing sequential runner without launching another
Cargo command, changing source or repeating any successful test. The persisted
queue reached `complete` with `source_hashes_match=true`. The read-only observer
process exited 0. A separate SHA256 read of all three current implementation files
also matched the frozen-source hashes. The queue was past both finally-restored
mutations before this session began; no mutation remains active.

All commands below ran through the pinned Cargo/MSVC wrapper in the original
`rtk proxy python .tmp-followup-qa.py` sequential runner. Durations include wrapper
overhead, and results were read from the persisted stage records and full logs.

| Gate | Actual result |
|---|---|
| Scoped pinned rustfmt on the two changed modules | PASS, exit 0, 0.58 s |
| `scripts/cargo-windows.cmd test -p drape-core --locked recovery::tests` | PASS, exit 0, 16 focused tests, 14.49 s |
| `scripts/cargo-windows.cmd test -p drape-shell-windows --locked config_publication::tests` | PASS, exit 0, 14 focused tests, 14.48 s |
| Duplicate-Restore guard mutation | Expected rejection, exit 101, named regression FAILED, 11.20 s; exact bytes restored |
| Replacement-error-1176 mutation | Expected rejection, exit 101, named regression FAILED, 15.09 s; exact bytes restored |
| `scripts/cargo-windows.cmd build --workspace --release --locked` | PASS, exit 0, 103.12 s |
| `scripts/cargo-windows.cmd fmt --all -- --check` | PASS, exit 0, 8.71 s |
| `scripts/cargo-windows.cmd clippy --workspace --all-targets --locked -- -D warnings` | PASS, exit 0, 16.18 s |
| `scripts/cargo-windows.cmd test --workspace --locked` | PASS, exit 0, **220 passed, 0 failed**, 63.63 s |
| `python scripts/check-rust-boundaries.py` | PASS, exit 0, **8 tests**, 94.54 s including runner overhead |
| `scripts/cargo-windows.cmd llvm-cov -p drape-core --locked --summary-only` | PASS, exit 0, 14.78 s; **Core line coverage 92.28% (1,483/1,607)** |

The workspace count is the sum of the existing successful suite summaries,
including zero-test doc suites; no inventory rerun was needed. Recovery module
line coverage is **96.76% (628/649)**. Core LLVM region coverage, a different
metric, is **89.60%**. The 80% Core line-coverage gate is satisfied.

The eight boundary tests actually run were:

- `test_actual_workspace_and_guard_dependency_boundaries`
- `test_core_and_ui_forbid_unsafe_and_platform_access`
- `test_fake_adapters_are_rejected_as_a_production_dependency`
- `test_forbidden_core_ui_dependency_mutation_is_rejected`
- `test_guard_ui_dependency_mutation_is_rejected`
- `test_infrastructure_shell_build_dependency_mutation_is_rejected`
- `test_native_binding_dependency_is_rejected_in_shared_crates`
- `test_shared_ui_shell_dev_dependency_mutation_is_rejected`

The final queue tested the corrected quarantine policy, including both named
review regressions above, after source freeze and formatting. Independent QA and
architect review accept these bounded coordination/classification slices for
partial REVIEW. Existing production capability reporting and native mutation
remain disabled. No full R0-05 or R1-02 acceptance, DONE, commit, merge or push is
implied.

Native configuration confinement/publication, authenticated recovery, App/Guard
composition, genuine process termination and restoration, filesystem/storage
durability, Windows 10/11 VM acceptance, DPI/monitor coverage and end-to-end UI
remain untested by this continuation. Successful pure policy tests do not prove
that Windows supplies the assumed observations or intermediate states. The host
identity recorded above is not a supported-platform matrix result.

Ignored `.tmp-followup-*` runner/configuration/log files retain the raw evidence
until the orchestrator chooses to remove those generated artifacts. No cleanup of
user files or desktop content is authorized or performed by this QA record.
