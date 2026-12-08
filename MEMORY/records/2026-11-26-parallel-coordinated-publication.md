# Recovery retry authority and exact-byte publication admission

Date: 2026-11-26. The owner requested parallel implementation with at most
20 assistant turns per agent session. Existing dirty changes and branch are
preserved; no commit, merge, push or DONE is implied.

## Ownership and approved scope

The same two complete tasks remain WIP; this round introduces no additional
task. `recovery_continue` (core-engineer) takes R0-05 from `recovery_next`,
owning only `crates/drape-core/src/recovery.rs` and its
[record](./2026-11-26-R0-05-coordinated-continuation.md).
`persistence_continue` (shell-engineer-windows) takes R1-02 from
`persistence_next`, owning only
`crates/drape-shell-windows/src/config_publication.rs` and its
[record](./2026-11-26-R1-02-publication-binding-continuation.md).
`qa_continue` owns the sole sequential verification queue and the
[QA record](./2026-11-26-parallel-coordinated-publication-qa.md).
The root orchestrator owns shared task/continuity files and provides architect
review under ADR-029. Each session has an explicit 20-turn ceiling and must
reserve its final handoff before exhausting it.

Architect approval precedes implementation. R0-05 corrects retry entry from
Suspended/Ambiguous under draft-6 dispatch ordering: reacquire a bounded snapshot
and positively revalidate retained authority before a new recovery write.
Pending-work fencing, record-write prohibition and terminal-Safe cleanup keep
their precedence. This is still the pure experimental prototype authorized by
ADR-033, with no visibility command or production wiring.

R1-02 strengthens the existing registry publication admission: compare the
adapter-supplied observed byte slice to retained expected bytes after validating
token/root/object/namespace provenance and before reserving publication. Mismatch
poisons eligible data, cannot revive consumed/uncertain states and cannot reserve
the shared namespace gate. Native bounded rereading, revision/confined-object
provenance and residual races remain the future adapter's responsibility.
This shell-local signature change does not change a Core port or schema.

Graph tools were not available in the supplied catalog; bounded RTK reads were
used. No installed skill applies to these Rust correctness changes. Authors
write tests first and run no verification; QA executes RED before implementation
and final sequential checks after source freeze. No native desktop, Explorer,
registry or user-config operation is part of this round.

## Verification and remaining acceptance

Implementation, independent source review and current QA evidence are pending
at this claim checkpoint. Historical test counts are not rerun evidence.
No acceptance item is waived. Full recovery protocol, authenticated native
coordination, filesystem durability, App/Guard integration and Windows 10/11
VM evidence remain required before complete task acceptance.

## Subsequent handoff checkpoint

`persistence_continue` completed the shell-local exact-byte admission and wrote
the [implementation record](./2026-11-26-R1-02-publication-binding-continuation.md)
within 19/20 turns. QA initially reported 33 focused publication tests green and
37 recovery tests green, but the latter preceded architect rejection of the
overbroad loss-event route. The queue stopped before either mutation or integrated
gates. The [interrupted QA record](./2026-11-26-parallel-coordinated-publication-qa.md)
is explicit that recovery's source restoration cannot be proven byte-identical:
the mutation had no saved pre-hash. Do not use its initial recovery GREEN as
acceptance.

`recovery_finalize` takes a fresh bounded session to place the reacquisition
only on explicit Restore and preserve specialized HostLost/ExternalChange paths,
with a new negative regression. `qa_finalization` now owns the sole queue in a
fresh bounded session; no Cargo commands run concurrently. Final implementation
and integrated evidence are pending. Both full tasks remain WIP. No native or
user-file operation, commit, merge or DONE is implied.
