# R1-02 pre-mutation unchanged-binding proof

Date: 2026-11-27. Role: shell-engineer-windows (`publication_resume`), taking
the existing R1-02 WIP handoff from `persistence_nov27`. The owner requested
parallel implementation with a maximum of 20 turns per agent session.
Existing dirty work is preserved; no commit, merge or DONE is implied.

## Approved correction

Root architect approved a narrow correction to the experimental pure policy in
`crates/drape-shell-windows/src/config_publication.rs`. The
[R1-02 spec](../specs/R1-02-durable-config.md),
[data model](../../docs/ARCHITECTURE/02-DATA-MODEL.md) and ADR-030 require
`NotCommitted` to retain the previous destination and existing managed entries.
Quarantine `NotMoved` likewise requires the unchanged expected source.

The existing `BeforeMutation` branch accepted `no_adapter_mutation` and
`existing_entries_unchanged` alone, even with unavailable, missing or foreign
source observations. That provenance establishes no adapter call, but does not
establish the required unchanged source/destination. Returning a definitive
result reopened the shared namespace gate on insufficient proof.

The correction requires operation-specific unchanged-binding proof in addition
to both existing provenance checks: CreateNew needs an unchanged destination;
Replace needs the expected exact previous current object; Quarantine needs that
source, an unchanged destination and an absent or preexisting foreign quarantine
entry. It does not require a temporary object before mutation. Native success
remains immutable; the separate backup-preparation and conflict paths retain
their semantics. No external-writer compare-and-swap guarantee is claimed.

## Tests-first handoff

`before_mutation_requires_operation_specific_unchanged_bindings` was authored
before production changes. It covers absent, unavailable and foreign source
bindings; incomplete identity and byte proof; missing no-mutation/destination
proof; fail-closed gate retention; and positive unchanged bindings without
temporary observations. Two older positive tests intentionally accepted an
unavailable source; their fixtures now supply the proof required by the contract.
The author ran no verification command. Sole sequential QA owns behavioral RED,
focused GREEN, formatting, mutation and integrated gates; final evidence belongs
to its round record.

Sole QA confirmed behavioral RED (exit 101) at the new regression: actual
`NotCommitted`, expected `Indeterminate`; log
`%TEMP%/drape-resumed-publication-red.log`. Only then did the author add the
operation-specific guard. Source is frozen for a fresh sole QA session because
the RED session reached its 20-turn ceiling. This implementation session used
20 tool turns plus this durable handoff; no passing result is claimed here.

## Limits

No Core port, manifest, schema, capability, native call, filesystem adapter or
App wiring changes. No user-file, Desktop, registry, Explorer or process action.
Graph tools were unavailable, so bounded RTK source reads were used. Native
confinement, identity/revision acquisition, publication, durability, cleanup,
Windows 10/11 and storage/power-loss acceptance remain untested. This is a pure
classification correction, not native filesystem evidence; R1-02 remains WIP.

### Handoff shell-engineer-windows → QA/orchestrator · 2026-11-27

- Context: pre-mutation execution provenance must not replace unchanged-binding proof.
- Done: tests-first regression and approved narrow policy correction.
- Not done: native adapter, App integration and Windows acceptance.
- Contract/interface changed: none; shell-local classifier behavior only.
- How to verify: sole QA runs the new test, publication suite, mutation removing
  the operation-specific guard with exact source restoration, then integrated gates.
- Risks: caller-supplied evidence is still an assertion, not native authority.
