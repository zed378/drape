# R0-05 explicit Restore retry reacquisition

Date: 2026-11-26. Role: core-engineer (`recovery_finalize`), fresh handoff
session after the prior 20-turn ceiling. Existing R0-05 remains WIP. No commit,
merge, DONE or native acceptance is implied.

## Scope and decision

The owner-authorized scope is the existing pure prototype in
`crates/drape-core/src/recovery.rs`, under ADR-033 and draft-6. The previous
session's attempt to put `Idle`/`Suspended`/`Ambiguous` reacquisition in generic
`interrupt()` incorrectly changed the specialized `HostLost` and `ExternalChange`
routes. This session removes that generic branch and handles acquisition only in
explicit `Event::Restore`, after the active duplicate-restore guard.

For `Idle`, `Suspended` or `Ambiguous`, explicit Restore now reacquires only when
there is no write prohibition, terminal-Safe obligation or outstanding effect.
It sets the restore-only/purpose context before the bounded acquisition. All
other Restore events continue through existing interruption/fencing/cleanup
routing. HostLost and ExternalChange retain their authority-held
`WriteRestorePending` behavior, including their respective host-wait and
visible-only markers.

No Core port, native API, schema, capability or production wiring changes. The
module remains experimental pure coordination; inputs are adapter classifications,
not proof of authority or desktop state.

## Tests-first evidence

The earlier session reported behavioral RED for the three `restore_retry_*`
tests and the corrected duplicate regression. Its broad implementation was
rejected in architect review. QA interrupted its attempted source mutation and
reinserted the removed branch; because no pre-mutation hash had been saved,
exact-byte restoration of that intermediate source cannot be certified. The
restored broad branch was not accepted.

This session narrowed `restore_retry_reacquires_before_using_retained_authority`
to explicit Restore and limited the acquisition-exhaustion case to that event.
Before implementation, sole QA confirmed behavioral RED in
`suspended_host_and_external_loss_keep_specialized_restore_route`: the broad
branch acquired a snapshot instead of preserving the draft-6 specialized
`WriteRestorePending` route. The production change above followed that RED.

The final implementation source was handed to sole QA for focused GREEN and an
exact-byte behavioral mutation with a persisted pre-mutation backup/hash. Final
GREEN, mutation, format and integrated gates are pending this record's author
checkpoint; no test pass is claimed here.

Relevant named tests:

- `restore_retry_reacquires_before_using_retained_authority`
- `restore_retry_uses_fresh_owner_and_authority_classification`
- `restore_retry_cannot_replenish_exhausted_acquisition_allowance`
- `suspended_host_and_external_loss_keep_specialized_restore_route`
- `duplicate_restore_keeps_matching_write_failure_observable`

## Handoff

- Done: narrowed the retry entry to explicit Restore, preserved specialized loss
  routing, and added a behavioral regression for that routing.
- Not done: sole-QA focused GREEN, corrected-source mutation, workspace gates,
  full protocol acceptance, native integration or Windows VM evidence.
- Contract/interface changed: none; experimental Core state-machine behavior
  only.
- How to verify: QA runs `restore_retry_`,
  `suspended_host_and_external_loss_keep_specialized_restore_route` and the
  duplicate regression, then a mutation removing only explicit Restore's
  reacquisition arm with exact-byte restoration.
- Risks: this pure state machine does not establish authenticated authority,
  native recovery, App/Guard lifecycle or desktop-icon restoration.
