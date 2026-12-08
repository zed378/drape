# R0-05 / R1-02 protocol and publication QA

Date: 2026-11-26. Sole validation executor: `qa_cont`, with read-only observation
and final evidence integration handed to the orchestrator after QA turn 20.
Implementation sessions finished within 20 turns. No second Cargo queue ran.

## Tests-first evidence

`scripts/cargo-windows.cmd test -p drape-core --locked recovery::tests` ran before
the correction: 20 tests, 18 passed, two behavioral failures. Both expected
`ReadyForRecovery` but received `Pending`:

- `definite_suspension_failure_retains_prior_durable_recovery_handoff`
- `failed_suspension_handoff_preserves_host_wait_and_refreshes_fenced_evidence`

Negative contrasts passed. Publication tests produced compile RED with five
E0433 missing-`PublicationGate` errors before its implementation. That compile
failure proves the test preceded the new API; behavioral sensitivity is assessed
separately by the approved gate mutation.

## Static review and frozen queue

Architect and independent QA accept the bounded source changes subject to final
verification. Both authors authorized scoped rustfmt and exact-byte-restored
mutations. No native operation or production capability was added.

The sole sequential runner is `rtk proxy python .tmp-protocol-qa.py`. Its state is
`.tmp-protocol-qa-qa-state.json`; logs are `.tmp-protocol-qa-<stage>.log`.
The final `complete` stage must include `source_hashes_match=true` for the two
implementation files and existing shell export. The runner restores each mutation
inside `finally` before admitting later gates.

QA handed off the running queue at turn 20. Its separate checkpoint-writing
process did not leave a record file; the orchestrator created this record after
confirming that writer was no longer running. The validation process continued.
The orchestrator observed focused GREEN: **22 recovery tests** and **18 publication
tests**, both exit 0. Scoped pinned rustfmt passed. Both mutation runs exited 101
with their required named behavioral failure:

- Disabling the prior-durable-record failure guard failed
  `recovery::tests::definite_suspension_failure_retains_prior_durable_recovery_handoff`.
- Clearing the gate after an indeterminate result failed
  `config_publication::tests::publication_gate_indeterminate_blocks_every_publication_kind`.

Both mutations were restored byte-for-byte before Release admission. Locked
workspace Release and global format check passed. Remaining integrated results
are pending at this checkpoint.

## Not tested / not determined

Native authoritative visibility, actual process-death recovery, App/Guard/CLI
integration, IPC authentication, native filesystem confinement/publication,
power-loss durability, Windows 10/11 builds, DPI/monitor and UI acceptance remain
open. This is pure protocol/policy verification, not native safety acceptance.
No Explorer, user Desktop content or registry was changed. Full tasks remain WIP;
no commit, merge, push, DONE or release acceptance is implied.


## Final sequential results

The persisted queue reached complete with source_hashes_match=true; independently
read SHA-256 values also match the frozen hashes for both changed Rust modules and
the existing Windows module export. The full sequence ran through
scripts/cargo-windows.cmd with the locked workspace/toolchain:

| Check | Result |
|---|---|
| Scoped pinned rustfmt (recovery and publication modules) | PASS, exit 0 |
| 	est -p drape-core --locked recovery::tests | PASS, 22 tests |
| 	est -p drape-shell-windows --locked config_publication::tests | PASS, 18 tests |
| Disable durable recovery handoff guard | Rejected, exit 101; named recovery regression failed; exact bytes restored |
| Reopen publication gate after Indeterminate | Rejected, exit 101; publication_gate_indeterminate_blocks_every_publication_kind failed; exact bytes restored |
| uild --workspace --release --locked | PASS, exit 0 |
|
mt --all -- --check | PASS, exit 0 |
| clippy --workspace --all-targets --locked -- -D warnings | PASS, exit 0 |
| 	est --workspace --locked | PASS, 230 passed, 0 failed |
| python scripts/check-rust-boundaries.py | PASS, 8 architecture/boundary tests |
| llvm-cov -p drape-core --locked --summary-only | PASS, Core line coverage **90.34%** (2,226/2,464);
ecovery.rs **94.29%** (1,040/1,103) |
| Local links in the eight continuation/task/index/change records | PASS, 151 relative links resolved |

The eight boundary tests include 	est_actual_workspace_and_guard_dependency_boundaries,
	est_core_and_ui_forbid_unsafe_and_platform_access, 	est_fake_adapters_are_rejected_as_a_production_dependency,
	est_forbidden_core_ui_dependency_mutation_is_rejected,
	est_guard_ui_dependency_mutation_is_rejected,
	est_infrastructure_shell_build_dependency_mutation_is_rejected,
	est_native_binding_dependency_is_rejected_in_shared_crates and
	est_shared_ui_shell_dev_dependency_is_rejected.

Clippy returned exit 0 with warnings denied. Cargo emitted the environment warning
that hard-linking the incremental cache failed and it copied files instead, plus
a build-script generated-warning summary for drape-ui; no source lint failed.
The repository-wide git diff --check reported one trailing space at line 7 of the
already-dirty MEMORY/specs/R0-05-native-icon-recovery.md, outside this continuation's
edits. It was left untouched. The continuation's eight document files had no
missing relative links. No generated QA log/config was deleted; .tmp-protocol-qa-*
artifacts remain available for audit.

Full native recovery, authenticated App/Guard/CLI coordination, Windows filesystem
confinement/publication, storage durability, Windows 10/11 VM, UI and display-matrix
acceptance remain untested. The bounded slices pass their pure verification but do
not complete R0-05 or R1-02; both remain WIP. No commit, merge, push, desktop action
or DONE status is implied.
