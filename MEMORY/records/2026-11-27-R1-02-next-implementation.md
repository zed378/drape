# R1-02 owned temporary cleanup reservation

Date: 2026-11-27. Role: shell-engineer-windows (`publication_continue`).
The owner requested parallel continuation with at most 20 turns per agent
session. Existing dirty work is preserved; no commit, merge or DONE is implied.

## Scope and decision

Root architect approved the next bounded shell-local pure policy slice against
the [R1-02 cleanup specification](../specs/R1-02-durable-config.md): a live
writer, root, token generation and object identity must precede owned cleanup;
an unresolved publication or quarantine blocks cleanup. No Core port, schema,
manifest, native call or application wiring changes.

`TemporaryRegistry::begin_cleanup` shares the registry's existing namespace
gate. A guard poisons publication eligibility before native handoff. Successful
Deleted or definitively AlreadyAbsent completion leaves a Removed tombstone;
retained identities, expected bytes and capacity accounting are never evicted
or reused. Definite failure releases namespace admission but retains Poisoned
state, allowing safe cleanup retry without publication replay. Unknown or
abandoned completion retains the namespace stop and all evidence. A Deleted
completion after an asserted missing observation is contradictory and stopped.

`None` as the observed object means an adapter-established definitive missing
result, never access denial or unavailable evidence. `Some` requires matching
owned identity. These caller assertions establish no native identity,
confinement or handle-deletion authority. Native integration must maintain the
ownership observation through handle-based deletion.

## Tests-first checkpoint

Sole QA confirmed compiled behavioral RED for
`temporary_registry_cleanup_preserves_namespace_and_owned_identity`: the
conservative new-API stub returned `Temporary(InvalidState)` instead of the
required `InvalidToken`. Only after that RED did production implementation
replace the rejecting stub. Source is frozen for sole-QA formatting and GREEN.
The author ran no verification command.

New named tests also cover
`temporary_registry_cleanup_uncertainty_blocks_quarantine_and_new_writers`,
`temporary_registry_cleanup_failure_never_revives_publication` and
`temporary_registry_cleanup_rejects_stale_authority_and_contradictory_completion`.
Suggested behavioral mutation: remove the assignment reserving the shared gate
in `begin_cleanup`; the uncertainty test must reject it. Restore exact source
bytes and verify hashes afterward. Integrated gates and native evidence remain
pending at author handoff; no pass is claimed here.

### Handoff shell-engineer-windows → QA/orchestrator · 2026-11-27

- Done: approved cleanup reservation, tombstone and failure/uncertainty policy;
  tests-first compiled RED; four named tests. Source frozen within 20 turns.
- Not done: focused GREEN, formatting, mutation and integrated gates; real
  Windows adapter, handle ownership/confinement, App integration and OS matrix.
- Contract/interface changed: shell-local API only; Core unchanged.
- How to verify: sole QA runs `temporary_registry_cleanup`, full publication
  suite, suggested mutation and sequential locked workspace gates.
- Risks: caller assertions are not native evidence; no real filesystem,
  Desktop, Explorer, registry or process operation occurred.
