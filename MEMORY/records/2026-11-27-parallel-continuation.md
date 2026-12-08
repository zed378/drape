# Parallel recovery and publication continuation

Date: 2026-11-27. The owner requested parallel implementation with a maximum
of 20 assistant turns per agent session. No commit, merge, push or DONE is
implied. The existing dirty workspace and branch are preserved.

## Ownership and scope

The same two full tasks remain WIP. `recovery_nov27` takes R0-05 from
`recovery_finalize` as core-engineer, owning only
`crates/drape-core/src/recovery.rs` and its
[record](./2026-11-27-R0-05-recovery-continuation.md).
`persistence_nov27` takes R1-02 from `persistence_continue` as
shell-engineer-windows, owning only
`crates/drape-shell-windows/src/config_publication.rs` and its
[record](./2026-11-27-R1-02-publication-continuation.md).
`qa_nov27` owns the sole sequential verification queue and its
[QA record](./2026-11-27-parallel-continuation-qa.md). Each agent has an explicit
20-turn ceiling and reserves a durable final handoff. Root owns shared
task/continuity documents and provides architect review under ADR-029.

Architect approval precedes each bounded change. Recovery addresses uncertain
terminal authority release: retain Safe cleanup obligations but reacquire/fence
before retrying cleanup, as required by draft-6. The pure prototype remains
unconnected under ADR-033. Architect-approved publication scope adds a
shell-local quarantine admission method on the existing temporary registry.
It validates writer/root provenance and reserves the same retained namespace
gate as saves, so uncertain or abandoned quarantine stops later saves and
uncertain saves stop quarantine, including across writer generations. Expected
revision, confinement and source-object validation remain prerequisites of the
future native adapter; this seam establishes no native authority.

Authors write tests first; sole QA runs behavioral RED before implementation,
then focused GREEN, bounded mutations with full-byte backup/hash restoration
and sequential integrated gates after source freeze. Graph tools were absent
from the tool catalog, so bounded RTK source/document reads are used. No
installed skill applies to these Rust correctness changes.

## Evidence and limits

Current-round verification is pending. Prior test totals are historical, not
rerun evidence. No desktop visibility, Explorer, registry, process or user-config
operation is included. Full native recovery/filesystem implementation,
App/Guard integration and supported Windows 10/11 evidence remain outstanding.
Both complete tasks remain WIP; no acceptance requirement is waived.
