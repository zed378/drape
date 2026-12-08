# R0-05 acquisition-time succession fix: final integrated QA

Date: 2026-11-30. Role: sole QA. Session ceiling: 20 assistant turns. This
queue ran serially with locked dependencies and `CARGO_INCREMENTAL=0`; QA did
not edit production or test source. The only source write was a documented
behavioral mutation, restored in `finally`. No native desktop, Guard, Explorer,
user configuration, commit, merge or push was used.

## Focused evidence

`recovery::tests` passed **35 passed, 0 failed**. The named regression
`recovery::tests::acquisition_retains_succession_evidence_until_fence` passed
focused GREEN.

The mutation changed the acquisition owner-match condition to `&& false`. The
compiled regression rejected it at the intended assertion, `authenticated
succession evidence during acquisition must route to fencing` (exit 101; 0
passed, 1 failed). Full source restoration hashes match:

| Checkpoint | SHA-256 |
|---|---|
| Before mutation | `e76832312f26d0fa4659949ca20f22c13be4238dfc30d0dc9d7b33360e86746d` |
| Backup | `e76832312f26d0fa4659949ca20f22c13be4238dfc30d0dc9d7b33360e86746d` |
| Restored | `e76832312f26d0fa4659949ca20f22c13be4238dfc30d0dc9d7b33360e86746d` |

## Integrated gates

All gates passed in order:

- locked workspace Release build: exit 0, 42.00 s;
- `fmt --all -- --check`: exit 0, 4.90 s;
- denied-warning workspace Clippy: exit 0, 13.89 s;
- locked workspace tests: exit 0; named result lines include 48 Core,
  119 shell, 42 infrastructure and all remaining workspace suites with zero
  failures;
- `drape-shell-windows --features recovery`: 119 passed, 0 failed;
- Rust architecture boundaries: 8 tests passed, 77.137 s;
- Core llvm-cov: 2666/2797 lines, **95.32%**, threshold 80% passed;
- coverage checker: exit 0.

Exact commands, logs and durations are in `.tmp/a20-qa/results.json` and its
adjacent logs. The mutation script and backup remain in `.tmp/a20-qa`.

## Limits and handoff

This accepts the bounded pure recovery change and its integrated local gates.
Native recovery, Guard/IPC, forced-kill/next-start behavior, real desktop icon
state, Windows 10/11 build-DPI-monitor matrix and full R0-05 acceptance remain
untested. R0-05 stays WIP; no DONE, merge or release claim follows.
