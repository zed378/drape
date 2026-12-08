# R0-05 / R1-02 recovery budget and temporary lifecycle QA

Date: 2026-11-26. Sole verification executor: `qa_round`. The owner requested
parallel implementation with at most 20 assistant turns per agent session.
Existing dirty source and prior records are preserved; no commit is implied.

## Tests-first checkpoint

Before either implementation, the sole sequential queue ran:

- `rtk proxy scripts/cargo-windows.cmd test -p drape-core --locked recovery::read_budget_tests::recovery_read_budget_`
  returned exit 1: 61 compile errors (E0412/E0422/E0433) for missing recovery budget
  types. This is compile RED, not behavioral RED; no new assertion executed.
- `rtk proxy scripts/cargo-windows.cmd test -p drape-shell-windows --locked temporary_lifecycle_`
  returned exit 1: 22 compile errors (E0412/E0433) for missing temporary lifecycle
  types. This is compile RED, not behavioral RED; no new assertion executed.

Both authors were notified only after the respective process completed. No
overlapping Cargo process ran. Implementation authors execute no verification.

## Final sequential results

After both authors froze their assigned files and root reviewed the source, the
sole QA queue applied scoped pinned rustfmt and ran these focused GREEN suites:

- `recovery::` — **28 passed**, including all six `recovery_read_budget_*`
  regressions.
- `config_publication::tests` — **24 passed**, including all six
  `temporary_lifecycle_*` regressions.

Two approved mutations were run serially and rejected with exit 101:

- The recovery budget admission predicate was bypassed; named test
  `recovery_read_budget_invalid_exhausted_and_overflow_never_write` failed.
- The `Synced` temporary publication requirement was bypassed; named test
  `temporary_lifecycle_requires_complete_write_and_sync_before_publication`
  failed.

The runner restored each exact source file in `finally`. Their restored SHA-256
values matched both frozen-source hashes. It then passed this sequential gate:

| Check | Evidence |
|---|---|
| Locked Release build | `scripts/cargo-windows.cmd build --workspace --release --locked` — exit 0 |
| Format | `scripts/cargo-windows.cmd fmt --all -- --check` — exit 0 |
| Clippy | `scripts/cargo-windows.cmd clippy --workspace --all-targets --locked -- -D warnings` — exit 0 |
| Workspace tests | `scripts/cargo-windows.cmd test --workspace --locked` — **242 passed** |
| Architecture boundaries | `python scripts/check-rust-boundaries.py` — **8 passed** |
| Core coverage | `scripts/cargo-windows.cmd llvm-cov -p drape-core --locked --summary-only` — **93.82% lines**, **91.29% regions**; `recovery.rs` **97.81% lines** |

Final persisted result: `source_hashes_match=true`. No mutation was active during
the integrated queue. QA source review accepted the bounded state transitions;
it did not establish adapter correctness or native behaviour.

## Limits

Pure deterministic seams do not establish native durability, identity, confinement,
authenticated ownership, App/Guard/CLI wiring, actual desktop restoration, or the
Windows 10/11 display/process-death matrix. No user files, Explorer, registry or
desktop visibility are changed. R0-05 and R1-02 remain WIP; no DONE or release claim.
