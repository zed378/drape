# R1-02 publication admission binds exact observed bytes

Date: 2026-11-26. Role: shell-engineer-windows (`persistence_continue`).
Existing R1-02 WIP handed off from `persistence_next`. Owner requested parallel
implementation with a maximum of 20 assistant turns per agent session. Existing
dirty changes are preserved; no commit, merge or DONE is implied.

## Scope and approval

Root architect approved binding exact observed temporary bytes at the existing
registry publication admission, after authority/namespace validation and before
lifecycle or gate reservation. This follows the prepublication reread requirement
in the [R1-02 spec](../specs/R1-02-durable-config.md). Only
`crates/drape-shell-windows/src/config_publication.rs` and this record are owned
by this session. Core ports, low-level lifecycle APIs and manifests are unchanged.
Graph tools were unavailable; source discovery used bounded RTK reads.

References: [previous registry record](./2026-11-26-R1-02-token-binding.md),
[publication gate record](./2026-11-26-R1-02-publication-continuation.md),
[data model](../../docs/ARCHITECTURE/02-DATA-MODEL.md),
[system architecture](../../docs/ARCHITECTURE/00-SYSTEM-ARCHITECTURE.md),
[Rust migration](../../docs/ARCHITECTURE/03-RUST-MIGRATION.md),
[Windows integration](../../docs/PLATFORM/00-WINDOWS-INTEGRATION.md),
[security](../../docs/SECURITY/00-SECURITY-AND-PRIVACY.md),
[coding standards](../../docs/ENGINEERING/00-CODING-STANDARDS.md),
[testing strategy](../../docs/TESTING/00-TESTING-STRATEGY.md), and ADR-029/030/031.

## Implementation

`TemporaryRegistry::begin_publication` now requires `observed_bytes` and compares
them exactly with the entry's retained expected bytes. Registry/writer generation,
root, object and namespace validation run first. Quarantine remains ineligible for
temporary publication. Foreign or stale authority cannot poison a valid entry.

A byte mismatch returns `WrongBytes` before gate reservation; `Empty`, `Written`
or `Synced` data becomes `Poisoned`. Supplying the expected bytes on a later call
cannot revive it. Already consumed or indeterminate evidence is never relabeled.
Rejecting one temporary's bytes does not block an unrelated valid temporary.
Comparison borrows byte slices and performs no new allocation. Existing positive
call sites supply the complete expected observation; no unchecked registry
publication entry point remains.

The caller still asserts that the supplied bytes are a complete fresh bounded
native observation of the validated object. This pure seam cannot establish
native file identity, root confinement, revision, exclusion, reread provenance,
flush or durability. It does not close the read-to-publication race, implement
the FileSystem adapter, enable cleanup or issue a native receipt. The separate
low-level lifecycle API remains a policy primitive with its documented external
binding requirements.

## Tests-first and QA handoff

Three tests and updated existing call sites were written before the production
signature or logic. Sole QA `qa_continue` ran the filter
`temporary_registry_publication_`: exit 1, 15 E0061 argument-count compile errors.
This is compile RED only; no assertion executed. Full implementation followed
that reported RED. The author executed no verification commands.

Named tests:

- `temporary_registry_publication_revalidates_exact_bytes_without_reserving_namespace`
- `temporary_registry_publication_validates_authority_before_bytes`
- `temporary_registry_publication_byte_mismatch_preserves_terminal_evidence`

The first test covers equal-length changed bytes, shorter bytes and longer bytes
for both CreateNew and Replace, poison irreversibility and unrelated admission.
The second covers wrong root/object and released writer before poisoning. The
third preserves consumed/indeterminate states and a stopped namespace.

Requested behavioral mutation: replace the unique
`if entry.expected != observed_bytes {` with `if false {`. The first named test
must reject it. Sole QA owns scoped rustfmt, focused GREEN, mutation with exact
source restoration and all final sequential workspace gates. Results are pending
at this author checkpoint and must be linked by the orchestrator when available.

No Desktop/user-file access, Explorer restart, registry/process/native filesystem
operation or icon visibility mutation occurred. Windows 10/11 build, NTFS/storage
and power-loss acceptance remain open; this pure policy has no DPI/monitor work.

### Handoff shell-engineer-windows to architect / QA

- Context: registry publication admitted caller-asserted object identity without
  binding a fresh exact-byte observation to its retained expected data.
- Done: mandatory byte admission at the existing registry entry point, three
  tests written first, updated positive calls and this record.
- Not done: native reread/provenance/confinement/publication, App integration and
  supported Windows/storage matrix.
- Contract/interface changed: shell-local experimental argument addition only.
- How to verify: sole QA filter `config_publication::tests`, named byte-check
  bypass mutation, sequential locked gates and architecture checks.
- Risks / surprises: supplied observations remain assertions, not native proof;
  a future adapter must verify the actual bounded observation protocol.
