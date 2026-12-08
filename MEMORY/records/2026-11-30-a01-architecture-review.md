# Ten-agent continuation: architecture review and implementation handoff

Date: 2026-11-30. Role: architect, agent `a01_architect` (1 of 10).
The owner requested parallel implementation, with at most 20 assistant turns
per delegated session. This reviewer changes only this record; existing dirty
source, specifications and task state are preserved. No validation command,
desktop operation, commit, merge or push was run by this reviewer.

## Authority and material reviewed

Reviewed `CLAUDE.md`, task conventions, the Rust migration cards, ADR-029
through ADR-033, the latest 2026-11-27 parallel-next implementation records,
the current recovery prototype and publication policy, the selected native
filesystem specification, the data model and Rust migration specification.
Graph tools were unavailable in the exposed catalog; bounded RTK source and
Markdown reads were used.

References:

- [Execution decisions](../DECISIONS.md), especially ADR-029 and ADR-033.
- [Recovery draft 6](../specs/R0-05-native-icon-recovery.md), dispatch rule 9
  and numbered invariant 12.
- [Config persistence specification](../specs/R1-02-durable-config.md), native
  Windows adapter decisions, confinement, bounded reads and outcome policy.
- [Recovery prototype](../../crates/drape-core/src/recovery.rs).
- [Publication policy](../../crates/drape-shell-windows/src/config_publication.rs).
- [Data model](../../docs/ARCHITECTURE/02-DATA-MODEL.md), File Locations.
- [Previous continuation](./2026-11-27-parallel-next.md).

## Approved R0-05 bounded correction

Agent `a02_recovery` identified that `snapshot` records accepted `Superseded`
as `visible_only` only after the Other/Uncertain responsible-owner branches.
Those branches return early. A later accepted Active snapshot can therefore
lose the prior supersession classification. This conflicts with dispatch rule
9 and invariant 12, which require supersession to survive mediation and failed
persistence. The existing Safe latch already addresses the analogous terminal
visibility requirement.

Architect scope approval: latch `visible_only` for an accepted, settled
Superseded snapshot before responsible-owner mediation, after the existing
record identity, settlement, epoch/revalidation and succession checks. Keep
owner mediation before every local write/cleanup. Retain that latch across
later Active classifications and mediation replies. Do not latch it from
rejected or unsettled snapshots or invalid authority classifications.
No Core port, wire format, schema, native action or capability changes.

The author must write positive owner/purpose/reply matrix regressions and
negative rejected/unsettled cases first. Sole QA must observe behavioral RED
before production edits, then focused GREEN and a meaningful rejected mutation
with exact source restoration. Implementation and final behavior review are
handed off; this record claims no passing test or final source acceptance.

## Native recovery gate remains closed

ADR-033 authorizes a pure state-machine prototype while the recovery spec is
unaccepted. It explicitly does not authorize native recovery implementation.
The current draft requires interface/recovery-format review and native evidence
before production adapters. Complete the prototype/spec joint acceptance before
wiring App, Guard or shell effects; do not translate ReadyForRecovery into a
native visibility command. Owner authorization for continued implementation
does not waive desktop-safety prerequisites.

## R1-02 next adapter boundary

The native filesystem specification already chooses a contract, so a bounded
shell-local read/confinement slice can proceed without changing Core ports.
Approval communicated to `a03_filesystem`: injected existing Drape-owned or
isolated test root only; reject remote/unverified/non-NTFS configurations,
reparse ancestors/leaves, multiple hard links and nonregular managed objects;
retain protective root/ancestor handles and validate object identity; bound
allocation, reads and EOF checks; distinguish missing, access denial, conflict,
oversize and cancellation. If a required protection cannot be established,
return Unsupported before admission. Keep native handles in shell RAII, with
reviewed unsafe and correct release APIs. This is scope approval, not proof
that the eventual implementation meets those requirements.

No publication, quarantine, cleanup or user Desktop operation is enabled by
this read-only slice. Real native behavior needs separate shell review,
isolated-directory tests and named Windows build/filesystem/storage evidence.
The existing pure publication registry classifies caller-supplied evidence;
it does not establish confinement, identity, durability or process exclusion.

## Unresolved specification contradiction

`docs/ARCHITECTURE/02-DATA-MODEL.md` places backups beneath `backup/` and corrupt
configs beneath `quarantine/`. The R1-02 native specification requires immediate
root children and flat GUID backup/quarantine names. Recognition of legacy
basenames alone does not cover the legacy subdirectories. No existing reviewed
resolution was established in this source review. Root was notified to record
the contradiction and resolve it through the deviation protocol before native
layout/discovery integration. This reviewer selects no new layout and changes
no specification. A confined current-config read or pure policy correction
does not require that choice; full legacy compatibility remains unproved.

## Handoff architect to orchestrator, implementers and QA

- Done: approved the bounded supersession fix and read-only native boundary;
  identified recovery acceptance and backup-layout prerequisites.
- Not done: implementation source review after edits, behavioral verification,
  complete spec acceptance, native adapters and supported Windows matrix.
- Contract/interface changed: none.
- How to verify: sole QA runs tests-first RED/GREEN, targeted mutations and
  sequential workspace gates after authors freeze; native claims require
  separate named environment evidence.
- Risks: pure trusted classifications are not native proofs; no requirement
  is waived and no task is declared DONE. This session hands off within the
  owner-requested 20-turn ceiling.
