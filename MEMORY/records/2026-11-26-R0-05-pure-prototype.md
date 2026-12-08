# R0-05 bounded pure coordination prototype

Date: 2026-11-26. Owner: core-engineer (`recovery_prototype`). Status: implementation checkpoint, not full R0-05 acceptance.

## Scope and authority

The owner requested parallel continuation with at most 20 turns per session. ADR-033 permits a pure prototype before specification acceptance. This slice is `crates/drape-core/src/recovery.rs`, exported from Core but called by no App, Guard or shell code. It introduces no production port, configuration format, capability or native visibility operation.

Read: CLAUDE.md, task conventions, R0-05 task/spec, ADR-032/033, the specification review record, architecture and Rust migration, Windows integration, Security, coding standards and testing strategy. Graph tools were unavailable, so scoped local reads were used. No external API claim or native experiment is made.

## Implemented subset

The kernel models acquisition, duplicate-owner signalling, live-owner restore mediation, succession fencing, restoration-suspension persistence and terminal disarm-before-release cleanup. A settled suspension is an explicit handoff to the remaining recovery machine, not an authorization to read or change visibility. Every effect is correlated with a monotonic identifier; stale replies do not consume pending work. Acquisition dispatches share a bounded process-local allowance.

Draft-6 review concerns covered by this subset:

- Matching owner-death/fence evidence survives an outstanding mediation request and sends failed or indeterminate mediation to fencing.
- Fence settlement without local authority reacquires before any persistence; same-actor revalidation does not start a hide.
- Invalid, unsupported, legacy and wrong-identity records latch a write prohibition across interruption events. Identity rejection precedes live-owner signalling or process-control effects.
- `Superseded` is distinct from unfinished phases and retains visible-only recovery. `Safe` stays terminal through cleanup failure and never re-enters suspension persistence.

The inputs represent adapter-established classifications. Scalar transaction, owner, epoch and effect identifiers in this experimental model are not OS identity, authentication or durable proof. No native adapter may treat the prototype as satisfying that trust boundary.

## Tests and evidence

Tests were written before implementation. The sole QA executor captured the focused red phase: E0412/E0433 for missing prototype types in the tests-only module. Verification commands are deliberately delegated to that executor; no green command is reported passed here until its evidence is supplied.

Root architect source review identified a stale-authority defect: an ordinary acquisition reply with authority None preserved a previously remembered epoch. Corrected every accepted coordinated snapshot to replace local authority, including None. `acquisition_none_never_reuses_retained_authority` covers both suspension-write and terminal-cleanup routes; neither may emit a mutation before a new positive grant/revalidation. No specification deviation was required.

Requested focus: `scripts/cargo-windows.cmd test -p drape-core --locked recovery::tests`.

Named tests include `owner_death_during_live_request_recovery`, `mediation_without_succession_never_takes_over`, `fence_authority_outcome_matrix`, `rejected_record_write_prohibition_all_events`, `rejected_record_identity_precedes_live_owner_control`, `superseded_acquisition_purpose_matrix`, `safe_terminal_after_cleanup_failure_all_events`, `safe_disarm_precedes_release_and_rearm_stays_disabled`, `stale_replies_and_duplicate_restore_preserve_pending_effect`, `acquisition_is_bounded_and_never_writes_without_authority`, and `transition_matrix_coordination_subset_all_pairs_is_deterministic`.

## Not implemented or determined

This is not the full closed-vocabulary machine. It does not implement hiding/rearm preparation, parsed v1 record validation, certificate validation, native observation/change, authenticated IPC, retry-episode authorization, durable read/attempt counters, process-local elapsed timers, host retry waits or waiter/result fanout. It does not claim all 26 invariants, every specification state/event pair, crash-boundary coverage, coverage percentage, native recovery acceptance or power-loss behavior. The matrix covers this coordination subset only.

Windows build, DPI and monitors are not relevant to these pure transitions and no Windows behavior was tested. Production hiding remains disabled; Q-24/Q-25/Q-26 remain unresolved. No commit, merge or DONE status is implied.

## Handoff core-engineer → architect / qa

- Context: draft-6 acquisition/mediation/fencing contradictions need executable examples under ADR-033.
- Done: bounded pure coordination subset and tests-first source.
- Not done: full protocol, production interfaces, native effects and acceptance evidence listed above.
- Contract/interface changed: experimental Core module only; existing ports unchanged.
- How to verify: focused recovery suite, then sole-QA locked workspace gates and architecture checks.
- Risks / surprises: trusted classifications are deliberately abstract; future native work needs independently reviewed identity/provenance, settlement and authority contracts. Source review and full-machine completion remain required.
