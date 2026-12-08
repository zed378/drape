# R0-05 recovery formatting handoff

Date: 2026-11-30. Role: core-engineer. This follow-up addresses only the
rustfmt checkpoint in [a16](./2026-11-30-a16-recovery-final-qa.md). The
production source formatter ran scoped to `drape-core`; no build, test,
Clippy, boundary, coverage or other gate was run. No commit, merge or push.

## Result

Command: `rtk proxy scripts/cargo-windows.cmd fmt -p drape-core`.
Exit code: `0`. The two `AcquireSnapshot` pending checks in
`crates/drape-core/src/recovery.rs` were wrapped according to rustfmt. The
existing `crates/drape-core/src/lib.rs` change exposing the recovery module
was not altered by formatting.

## Handoff to sole QA

The mutation and exact-byte restoration evidence in a16 predates this
format-only change; QA should repeat the mutation against the formatted source
and resume the serial integrated gates from the beginning. No GREEN or
integrated gate result beyond a16 is claimed here. Native recovery, Guard/IPC,
forced-kill behavior, Windows matrix and full R0-05 acceptance remain pending.
