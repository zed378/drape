# Next parallel implementation final QA

Date: 2026-11-27. Fresh sole sequential QA session continues the
[tests-first checkpoint](./2026-11-27-parallel-next-qa.md). The owner capped
each agent session at 20 assistant turns. Existing dirty changes are preserved;
no commit, merge or DONE is implied.

## Focused GREEN and review handoff

After production changes, `rtk proxy scripts/cargo-windows.cmd test -p
drape-core --locked recovery::` passed 44 tests, including
`newly_observed_safe_survives_owner_mediation_and_record_regression` and
`unaccepted_safe_snapshot_never_establishes_terminal_cleanup`.
The complete `config_publication::tests` suite passed 42 tests, including:

- `temporary_registry_cleanup_preserves_namespace_and_owned_identity`
- `temporary_registry_cleanup_uncertainty_blocks_quarantine_and_new_writers`
- `temporary_registry_cleanup_failure_never_revives_publication`
- `temporary_registry_cleanup_rejects_stale_authority_and_contradictory_completion`

The initial format check found wrapping differences in new assertions. QA
applied the explicitly delegated scoped rustfmt to Core and Windows shell.
Root architect accepted both bounded production changes and handed off two
extra negative assertions: stopped quarantine and publication must also deny
cleanup. QA added them to the existing registry tests without production
edits. All 42 publication tests passed again after formatting.

## Sequential verification queue

Both authors froze source before mutations/integrated gates. A single runner
stores exact commands' exit codes and log paths in
`%TEMP%/drape-next-final-results.json`; full logs use
`%TEMP%/drape-next-final-*.log`. Behavioral mutations back up complete files,
restore their exact bytes in `finally`, and verify SHA-256 before/after.
Both mutations compiled and failed their intended new regression assertion,
exit 101. Recovery moved the accepted Safe latch below owner mediation;
`newly_observed_safe_survives_owner_mediation_and_record_regression` rejected it.
Cleanup disabled namespace reservation in `begin_cleanup`;
`temporary_registry_cleanup_uncertainty_blocks_quarantine_and_new_writers`
rejected it. Complete source bytes were restored with matching hashes:

- Recovery: `a86d98c687edb8330ecc33dd9d27f44c576c1410bdd739db74bef7ed88697c56`
- Publication: `559363eda514b2ca0f8df8ac6119600f77a6d2cafd557966275bc667eee1ed0b`

Backups and per-mutation hash JSON are retained in TEMP. Locked Release build
passed (167.19 seconds) and format check passed (9.28 seconds). Remaining
Clippy/workspace/boundary/coverage checks continue in the existing serial
runner; historical results are not rerun evidence.

## Session ceiling handoff

This fresh QA session hands off at its 20-assistant-turn ceiling. The only
verification process is the existing serial runner, tool session 98437 in this
session; live handles are not inherited by replacement agents. Its script is
`%TEMP%/drape-next-final-runner.py`, with gate progress persisted after each
completion in `%TEMP%/drape-next-final-results.json` and named logs beside it.
Do not launch a second runner while this process remains active. It will
continue Clippy, workspace tests, boundaries, coverage and complete-source
coverage validation in sequence. A fresh QA session must inspect its final
results, record exact counts/coverage and any failures, and verify no process
remains active before declaring the queue complete. Source restoration after
both mutations is already verified above; no mutation remains in the tree.

## Completed queue verification

A fresh sole QA session (`qa_complete_queue`) inspected the persisted runner
results and full logs without launching another verification runner. Every
remaining gate completed successfully, exit 0:

| Gate | Result |
|---|---|
| Locked Release build | Passed, 167.19 seconds |
| Workspace format check | Passed, 9.28 seconds |
| Denied-warning Clippy, `CARGO_INCREMENTAL=0` | Passed, 71.08 seconds; no warning or error lines |
| Locked workspace tests | 276 passed, zero failed; 59.85 seconds |
| Architecture boundaries | All 8 tests passed; 72.03 seconds, including actual Cargo boundary mutations |
| Core llvm-cov, minimum 80% lines | Passed; 2522/2647 lines, 95.28%; 93.58% regions |
| Complete Core source coverage report check | Passed; same 2522/2647 source lines |

Named regression evidence remains the 44 recovery and 42 publication tests
listed above, both tests-first compiled RED assertions, both rejected behavioral
mutations, and the two stopped-publication/quarantine cleanup assertions.
The final SHA-256 values of both source files exactly match the restored hashes
above. A fresh process query found zero Python processes executing
`drape-next-final-runner.py`; the serial queue is complete with no active runner.
This verification session completes within its own 20-turn ceiling.

The process-inspection shell command initially had a quoting error, and a
temporary PowerShell inspection script was refused by the existing execution
policy. Neither ran a verification gate or changed that policy. A read-only
Python inspector then read the completed logs/coverage/hashes and queried the
runner process count successfully. No gate rerun or second runner was needed.

## Remaining limits

These checks exercise pure Core recovery policy and shell-local cleanup policy.
They do not establish native identity, authenticated IPC, Guard readiness or
restoration, filesystem confinement/durability, App/Guard integration,
forced-kill recovery, or the Windows 10/11 DPI/monitor matrix. No desktop,
Explorer, registry, process or user-config mutation is included. R0-05 and
R1-02 remain WIP; no acceptance requirement is waived.
