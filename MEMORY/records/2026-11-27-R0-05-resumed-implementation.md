# R0-05 terminal cleanup retry respects a fresh responsible owner

Date: 2026-11-27. Role: core-engineer (`recovery_resume`), taking the existing
R0-05 WIP handoff from `recovery_nov27`. The owner requested parallel
implementation with at most 20 assistant turns per agent session. Existing
dirty changes and the branch are preserved; no commit, merge or DONE is implied.

## Scope and architect decision

Root architect approved the bounded owner-precedence correction against
[draft-6](../specs/R0-05-native-icon-recovery.md), acquisition mapping rows
222-231 and invariant 8, within the pure ADR-033 prototype. The previously
recorded rustfmt mismatch was already corrected in the inherited source; QA
will verify formatting after the source freeze.

After an uncertain terminal authority release, cleanup correctly reacquires.
However, the next snapshot previously routed directly to terminal cleanup
before considering a newly classified live or uncertain responsible owner.
Without local authority this consumed another acquisition attempt rather than
mediating the owner's restore. Terminal Safe prohibits visibility work; it
does not bypass coordinated owner classification.

The surgical change moves retained-terminal cleanup after the existing
owner-routing match. It preserves the permanent Safe marker, matching disarm
completion, cleanup obligations and stale reply correlation. It changes no
Core port, wire schema, capability, native API or production wiring.

## Tests-first checkpoint

`terminal_cleanup_retry_mediates_fresh_live_or_uncertain_owner` was authored
before production changes. It covers live and uncertain fresh owners after
uncertain release, explicit Restore and a Normal Start under the retained
suspension latch, stale old-release replies, bounded owner mediation and
continued rejection of Rearm. Sole QA owns behavioral RED/GREEN, mutations,
formatting and the sequential integrated gates. The implementation author runs
no verification commands.

Sole QA confirmed behavioral RED before implementation: the regression failed
for `Other(11)` with `AcquireSnapshot` instead of `RequestOwnerRestore`, logged
at `%TEMP%/drape-resumed-recovery-red.log`. The production branch movement then
followed that result. Source is frozen for sole-QA focused GREEN, formatting,
mutation and integrated gates; no pass is claimed by this author checkpoint.

## Remaining acceptance

This pure subset establishes neither native owner identity/authority nor IPC,
actual release settlement, Guard operation, filesystem durability, App/Guard
integration, forced-kill recovery or the Windows 10/11 matrix. The complete
recovery spec/prototype still require joint acceptance; R0-05 remains WIP.
No desktop safety or other acceptance requirement is waived.

### Handoff core-engineer → QA/orchestrator · 2026-11-27

- Done: tests-first terminal-cleanup owner-mediation regression and the narrow
  branch movement; preserved existing dirty work. Session uses at most 20 turns.
- Not done: focused GREEN, mutation and integrated gates; native and VM evidence.
- Contract/interface changed: none; experimental pure prototype behavior only.
- How to verify: run `terminal_cleanup_retry_mediates_fresh_live_or_uncertain_owner`,
  the recovery suite and sequential gates. A bounded mutation moving terminal
  cleanup above owner classification must fail the named regression; restore
  the exact original source bytes and verify their hash.
- Risks: this does not establish native ownership or prove icon recovery.
