# R0-05 reacquire authority after uncertain cleanup release

Date: 2026-11-27. Role: core-engineer (`recovery_nov27`), taking the existing
R0-05 WIP handoff from `recovery_finalize`. The owner requested parallel
implementation with at most 20 assistant turns per agent session. Existing dirty
work and branch are preserved; no commit, merge or DONE is implied.

## Scope and approved behavior

Root architect approved a bounded correction within the experimental pure
`crates/drape-core/src/recovery.rs` prototype under ADR-033. Draft-6's
`Cleanup(Release)` indeterminate row requires reacquisition or fencing before
retrying cleanup. Its numbered invariant 23 retains matching cleanup obligations.
See the [recovery spec](../specs/R0-05-native-icon-recovery.md),
[previous retry record](./2026-11-26-R0-05-retry-finalization.md) and
[prior QA evidence](./2026-11-26-parallel-coordinated-publication-final-qa.md).

The existing uncertainty branch entered Ambiguous/Pending while remembering its
old authority epoch. A later Restore, HostLost or ExternalChange could therefore
retry ReleaseAuthority directly even though the earlier release might have
executed. Required correction: invalidate that retained authority after an
indeterminate or malformed matching release reply, preserving terminal Safe and
the completed matching disarm. Subsequent cleanup needs bounded acquisition;
an old RevalidatedRetained epoch cannot authorize it, while a fresh positive
grant may resume release only. Definite failure semantics remain unchanged.

No port, schema, native API, capability, App/Guard wiring or recovery policy is
changed. No desktop command, process control or user-file operation is involved.
Graph tools were unavailable; bounded RTK source/document reads were used. No
installed skill applies to this pure Rust correction.

## Tests-first checkpoint

Tests were written before production changes and handed to sole sequential QA:

- `uncertain_cleanup_release_reacquires_before_retry`
- `uncertain_cleanup_release_rejects_retained_epoch_and_exhausted_acquisition`
- `definite_cleanup_release_failure_retains_authorized_retry`

The first covers indeterminate and malformed successful payloads through Restore,
HostLost and ExternalChange and permits only matching terminal cleanup after a
new grant. The second checks absent authority, rejection of the released epoch
and acquisition exhaustion without replenishment. The third preserves definite
failure's still-authorized retry.

Behavioral RED was confirmed before the production edit: both
`uncertain_cleanup_release` tests failed with the old direct `ReleaseAuthority`
retry (log `%TEMP%/drape-nov27-recovery-red.log`). The production edit now clears
the retained authority epoch on an indeterminate or malformed release reply.
The author ran no verification commands. Sole QA owns focused GREEN, scoped
formatting,
behavioral mutation with exact-byte source restoration, workspace gates,
architecture tests and coverage; root records final evidence.

## Remaining acceptance

This subset does not prove native authority, release settlement, authenticated
coordination, filesystem durability, actual icon restoration, App/Guard
integration, forced-kill recovery or the Windows 10/11 matrix. The full recovery
spec/prototype still require joint acceptance; R0-05 remains WIP. No desktop
safety or other acceptance requirement is waived.

### Handoff core-engineer → QA/orchestrator · 2026-11-27

- Context: uncertain Cleanup(Release) must not replay a possibly applied release
  under the old authority epoch.
- Done: tests-first regression cases and the narrow authority invalidation edit;
  definite failure behavior is unchanged.
- Not done: QA GREEN, mutation and integrated gates; native protocol and VM
  evidence remain open.
- Contract/interface changed: none; pure `RecoveryPrototype` behavior only.
- How to verify: run `uncertain_cleanup_release` and
  `definite_cleanup_release_failure_retains_authorized_retry`, then mutate only
  the authority-clear line and require the focused test to fail with exact source
  restoration.
- Risks: this remains an experimental pure coordination subset and does not
  establish native release settlement or icon recovery.
