# Coordinated recovery budgets and temporary token binding QA

Date: 2026-11-26. Role: QA. Owner requested parallel implementation with a
maximum of 20 assistant turns per agent session. `qa_next` was the sole sequential
verification executor through its 20-turn ceiling; `qa_finish` then took the sole
QA role in a fresh session to close the persisted queue and environment issues.
No verification commands overlapped. Implementation authors executed no validation.
Existing dirty changes and branch are preserved; no commit or merge is implied.

## Tests-first RED

The initial tests-only snapshots were frozen before the respective implementations.
The sole queue ran the approved filters:

- `temporary_registry_`: exit 1, 17 missing-type E0412/E0433 errors.
- `budget_integration_`: exit 1, four E0412/E0599 missing-type/API errors.

These are compile RED results. No new behavioral assertion executed in either RED
run. Authors proceeded only after QA reported the corresponding completed run.

## Focused GREEN and behavioral mutations

After both authors froze source, QA applied scoped pinned rustfmt and ran:

- `rtk proxy scripts/cargo-windows.cmd test -p drape-core --locked recovery::`
  — **34 passed**, including all six new `budget_integration_*` tests.
- `rtk proxy scripts/cargo-windows.cmd test -p drape-shell-windows --locked config_publication::tests`
  — **30 passed**, including all six new `temporary_registry_*` tests.

Two sequential, approved load-bearing mutations were rejected with exit 101:

- Bypassing `busy && interruption` in the integrated recovery wrapper failed
  `budget_integration_losses_fence_pending_write_and_read`: it observed
  `WriteRestorePending` where `FenceSnapshot` was required.
- Bypassing registry writer provenance failed
  `temporary_registry_rejects_foreign_root_object_and_stale_writer`.

The runner restored the exact source bytes in `finally` after each mutation.
Persisted `source_hashes_match=true` and a second independent read-back after the
queue confirmed both SHA-256 values still match the frozen formatted source:

| Source | SHA-256 |
|---|---|
| `crates/drape-core/src/recovery.rs` | `a7cda2f8438c81085555595f7e17780b232f58c510e2149b621db9640ee3d8f1` |
| `crates/drape-shell-windows/src/config_publication.rs` | `51e3ab3c6a7dd4c3295aec6979f73eff78c3a3e34c7eb677784f175dbf4db06e` |

## Final sequential gates

The persisted queue ran the locked workspace gates after byte-exact mutation
restoration. QA inspected the complete logs, rather than deriving totals from
truncated output tails.

| Gate | Command / outcome |
|---|---|
| Release build | `rtk proxy scripts/cargo-windows.cmd build --workspace --release --locked` — exit 0, no warnings in the complete log |
| Format | `rtk proxy scripts/cargo-windows.cmd fmt --all -- --check` — exit 0 |
| Clippy | `rtk proxy scripts/cargo-windows.cmd clippy --workspace --all-targets --locked -- -D warnings` — initial exit 0 with an incremental-cache hard-link warning; clean sequential rerun described below |
| Workspace tests | `rtk proxy scripts/cargo-windows.cmd test --workspace --locked` — **254 passed**, zero failed; counted from every result line in the complete `workspace.log` |
| Core coverage | `rtk proxy scripts/cargo-windows.cmd llvm-cov -p drape-core --locked --summary-only` — exit 0; **94.39% lines**, **92.07% regions**; `recovery.rs` **97.92% lines** |
| Architecture boundaries | `rtk proxy python scripts/check-rust-boundaries.py` with repository-local Cargo/Rustup environment — **8 passed**, exit 0 |

The initial boundary invocation ran zero tests and exited 1 because its Python
subprocess could not find `cargo` on PATH (`WinError 2`). This was an invocation
environment failure, not a boundary acceptance result. After the queue ended,
`qa_finish` set process-local `CARGO_HOME`/`RUSTUP_HOME` to the repository's `.tools`
directories and prepended `.tools/cargo/bin` to PATH, then reran only the boundary
suite. All eight named architecture tests passed, including its isolated real-
metadata forbidden-dependency mutation tests. No source or manifests were changed.

The initial Clippy log reported that hard linking the incremental compilation
cache failed and files were copied instead; `drape-ui`'s build script carried that
toolchain warning despite exit 0. After boundaries finished, `qa_finish` reran the
same locked, denied-warning Clippy command with process-local `CARGO_INCREMENTAL=0`.
The rerun exited 0 and its complete log contains no warnings. No code change,
warning suppression or dependency-policy relaxation was used.

Detailed logs and machine-readable `results.json` are retained in the session's
`%TEMP%/drape-budget-binding-qa-*` directory; corrected invocations have separate
`boundaries-fixed.log` and `clippy-no-incremental.log` files. The original results
remain intact rather than disguising the failed environment invocation.

## Review and limits

Root's architect source review accepts the bounded integration: the wrapper fences
displaced budget/read work, retains relevant loss metadata, and does not reopen an
invalidated gate; the registry checks provenance, writer generation, observed
root/object and byte binding before lifecycle admission, retaining unresolved
namespace state across writer generations. The focused behavioral and mutation
results support those claims about these pure seams.

This is not full R0-05 or R1-02 acceptance. The copyable experimental source kernel,
caller-supplied counter/elapsed provenance, native identity truthfulness,
authenticated coordination, native filesystem confinement/durability, complete
protocol, App/Guard composition, process-death recovery and Windows 10/11 VM matrix
remain unimplemented or unverified. No actual visibility read/change, Desktop,
Explorer, registry or user-file operation was performed. Production hiding stays
disabled; both tasks remain WIP. Shared record/index/progress and final Markdown
link/whitespace checks are owned by root.
