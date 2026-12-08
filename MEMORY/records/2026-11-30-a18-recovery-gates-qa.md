# R0-05 acquisition-time succession fix: integrated QA checkpoint

Date: 2026-11-30. Role: sole QA. Session maximum: 20 assistant turns.
This queue ran serially through `scripts/cargo-windows.cmd` with locked
dependencies and `CARGO_INCREMENTAL=0`. QA edited no production/test source;
only the documented source mutation was written and then exactly restored.
No native desktop, Guard, user configuration, commit, merge or push was used.

## Focused tests and mutation

`recovery::tests` passed **35 tests, 0 failed**. The named test
`recovery::tests::acquisition_retains_succession_evidence_until_fence` passed
focused GREEN.

The mutation replaced the settled-snapshot acquisition-owner match condition
with `if false`. The compiled regression rejected this at the intended
assertion, `authenticated succession evidence during acquisition must route to
fencing` (exit 101; 0 passed, 1 failed). Two unused-variable warnings came from
the deliberate mutation; the failure was the expected behavioral assertion.

| Source checkpoint | SHA-256 |
|---|---|
| Before mutation | `ae1382190966cddc9a8b8ccf15af58bdf466466e9e3d91952ec9e9c488b623ce` |
| Full-byte backup | `ae1382190966cddc9a8b8ccf15af58bdf466466e9e3d91952ec9e9c488b623ce` |
| Restored source | `ae1382190966cddc9a8b8ccf15af58bdf466466e9e3d91952ec9e9c488b623ce` |

Logs, exact commands, durations and test-result lines are in
`.tmp/a18-qa/results.json` and adjacent logs; the source backup and hash JSON
are in the same directory.

## Integrated gate results

- `cargo build --workspace --release --locked`: passed in 65.10 seconds.
- `cargo fmt --all -- --check`: passed in 5.47 seconds.
- `cargo clippy --workspace --all-targets --locked -- -D warnings`: failed
  after 11.58 seconds on two `clippy::collapsible_if` diagnostics in
  `crates/drape-core/src/recovery.rs` around lines 2463 and 2471.

The queue stopped at the first failed gate. Workspace tests, the shell
`recovery` feature tests, architecture boundary checks and Core line coverage
were not run in this checkpoint. No coverage result is claimed.

## Limits and handoff

The source-owner formatting fix and a17 format checkpoint are superseded by
this Clippy finding. The Core owner must apply only the mechanical collapsible-
if repair, then a fresh sole QA session must repeat the mutation and the full
serial gate queue. Native protocol, Guard/IPC, forced-kill recovery, Windows
10/11 matrix and full R0-05 acceptance remain untested. This checkpoint does
not make R0-05 DONE or imply a commit/merge.
