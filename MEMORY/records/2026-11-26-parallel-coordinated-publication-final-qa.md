# Coordinated recovery retry and publication admission QA

Date: 2026-11-26. Sole QA sequential queue, bounded to 20 turns; this record is
the handoff checkpoint. No commit, native desktop action or user-config I/O.

## Tests-first, corrected source, and focused evidence

The prior `qa_continue` checkpoint records initial RED and explains why its
pre-correction 37-test recovery GREEN is not acceptance. During that interrupted
mutation, the broad branch was reinserted without a persisted original hash, so
that restoration is not byte-identity evidence. The recovery author then narrowed
the route to explicit `Event::Restore`, after duplicate handling, only for
Idle/Suspended/Ambiguous with no pending effect, write prohibition or terminal
Safe. Generic interruption retains the specialized HostLost and ExternalChange
routes. Root reviewed and accepted this source shape before final QA.

QA ran the tests-only `suspended_host_and_external_loss_keep_specialized_restore_route`
first; its expected behavioral RED observed `AcquireSnapshot` instead of
`WriteRestorePending`. After correction, focused GREEN passed:

- `restore_retry_`: 3 passed.
- `duplicate_restore_keeps_matching_write_failure_observable`: 1 passed.
- `suspended_host_and_external_loss_keep_specialized_restore_route`: 1 passed.
- `config_publication::tests`: 33 passed, including all three new publication
  byte-binding tests.

Earlier tests-first evidence remains in the [interrupted checkpoint](./2026-11-26-parallel-coordinated-publication-qa.md): the retry regressions failed against the old direct-write route, and publication call sites produced 15 E0061 errors before implementation (compile RED only).

## Behavioral mutations and exact restoration

For each mutation, the runner persisted the full source bytes in `%TEMP%` before
editing, recorded SHA-256 before/backup/after, ran the named test, and restored
inside `finally`. Both tests rejected the weakened implementation with exit 101;
the complete post-restoration hashes match:

| Mutation | Rejected test | Source SHA-256 before = backup = after |
|---|---|---|
| Disable explicit-Restore reacquisition gate | `restore_retry_reacquires_before_using_retained_authority` | `797247878b1a6acf41197dffd534b82f4d73d1deb761f2a000661923d5d09279` |
| Bypass exact expected-byte comparison | `temporary_registry_publication_revalidates_exact_bytes_without_reserving_namespace` | `773584d68445ecd3fc934ee12a7d7ffd7ee26bf44d3dcb6bd56cf54d415f7222` |

Backup files and complete mutation logs remain under
`%TEMP%/drape-coordinated-recovery-797247878b1a6acf41197dffd534b82f4d73d1deb761f2a000661923d5d09279.source.bak`,
`%TEMP%/drape-coordinated-publication-773584d68445ecd3fc934ee12a7d7ffd7ee26bf44d3dcb6bd56cf54d415f7222.source.bak`,
`%TEMP%/drape-coordinated-recovery-mutation.log` and
`%TEMP%/drape-coordinated-publication-mutation.log`.

## Sequential gates

| Gate | Result |
|---|---|
| `rtk proxy scripts/cargo-windows.cmd build --workspace --release --locked` | Exit 0; Release workspace completed in 43.90 seconds. |
| `rtk proxy scripts/cargo-windows.cmd fmt --all -- --check` | Exit 0. |
| `CARGO_INCREMENTAL=0 rtk proxy scripts/cargo-windows.cmd clippy --workspace --all-targets --locked -- -D warnings` | Exit 0; no warnings. |
| `rtk proxy scripts/cargo-windows.cmd test --workspace --locked` | Exit 0; full saved log reports 261 named tests passed, 0 failed, across 22 result suites. Log: `%TEMP%/drape-coordinated-workspace-final.log`. |
| `rtk proxy scripts/cargo-windows.cmd llvm-cov -p drape-core --locked --summary-only` | Exit 0; Core line coverage 92.67%, region coverage 88.68%; `recovery.rs` line coverage 96.31%. |
| `rtk proxy python scripts/check-rust-boundaries.py` with repo-local `.tools` Cargo/Rustup PATH | Root reran after the QA process-session handle was inaccessible from the root session: **8 passed**, 0 failed, including all dependency-boundary mutation checks; exit 0. |

The earlier full workspace command also exited 0. The complete test count above
comes from the second run's saved log, not the truncated transcript output.
Root checked 174 relative Markdown links across the current-round records, QA
checkpoints, index and task files; none are broken. A scoped trailing-whitespace
scan of those eight Markdown files found no issues. Root independently recomputed
the restored implementation hashes; both match the QA table above.

## Limits and handoff

These checks exercise pure recovery policy and shell-local publication admission;
they do not prove native coordination, actual Windows filesystem identity,
root confinement, durability, App/Guard integration, process-death recovery or
Windows 10/11 VM behavior. No Desktop, Explorer, registry, process or user-file
operation occurred. R0-05 and R1-02 remain WIP pending full protocol/native and
integration acceptance. No acceptance item is waived.

This QA session ends at its 20-turn limit. Root owns polling boundary session
54579, final link/whitespace checks, and adding this record to shared index,
progress and any appropriate changelog entry.
