# R1-02: conservative Windows literal path-key provider

Date: 2026-11-26. Role: shell-engineer-windows. Status: partial implementation,
ready for architect/QA review; no commit, merge or native filesystem acceptance.

## Scope and authority

The owner requested parallel implementation continuation with at most 20 turns
per session. This bounded R1-02 slice implements the existing Core `PathKeys`
contract without changing it. The root-confined Windows `FileSystem` adapter
remains pending; this provider performs no native call, I/O or lookup.

References: [R1-02 specification](../specs/R1-02-durable-config.md),
[persistence service handoff](./2026-11-26-R1-02-persistence-service.md),
[data model](../../docs/ARCHITECTURE/02-DATA-MODEL.md),
[Windows integration](../../docs/PLATFORM/00-WINDOWS-INTEGRATION.md),
[security](../../docs/SECURITY/00-SECURITY-AND-PRIVACY.md),
[coding standards](../../docs/ENGINEERING/00-CODING-STANDARDS.md),
[testing strategy](../../docs/TESTING/00-TESTING-STRATEGY.md), ADR-030/031.

## Changes and limits

`crates/drape-shell-windows/src/path_keys.rs` supplies `WindowsPathKeys` behind
the shell crate's Windows module gate. The key contains a version prefix and
four hexadecimal digits per original UTF-16 unit. No lossy Unicode conversion,
case folding, normalization, separator replacement, environment expansion,
relative-path resolution or prefix stripping occurs. Thus different literals
cannot accidentally merge, including unpaired surrogates and replacement
characters. Roots and UNC/extended prefixes remain literal.

This deliberately conservative implementation does not prove that different
spellings name the same object. Such aliases may remain separate references.
The existing port allows equivalence only when proven without lookup; no new
equivalence policy or Core interface is introduced. App must inject one provider
into enumeration, drops and persistence before using these keys together.

Traversal and output allocation are bounded at 32,767 UTF-16 units, matching
the existing shell native-input bound. Empty and NUL-containing literals return
`Unavailable`; longer input returns `LimitExceeded`. Keys encode private paths,
are not anonymized, and must not be logged. No App wiring, capability changes,
user-file access, Desktop access, icon hiding, registry change or process action
is added.

## Tests and verification handoff

Tests were written in source before the implementation. The implementation
agent did not execute verification commands, following ADR-029's single QA
queue. No red test run or passing result is claimed here.

Requested focused command:

```text
scripts/cargo-windows.cmd test -p drape-shell-windows --locked path_keys::tests
```

Named tests:

- `literal_keys_are_deterministic_and_versioned`
- `case_and_unicode_normalization_are_not_guessed`
- `stored_environment_syntax_is_literal`
- `roots_separators_and_extended_prefixes_are_preserved`
- `unpaired_surrogates_are_distinct_from_replacement_characters`
- `fixed_width_encoding_cannot_confuse_code_unit_boundaries`
- `empty_and_embedded_nul_paths_are_rejected`
- `path_work_is_bounded_in_utf16_units`
- `missing_network_and_cloud_literals_need_no_lookup`

QA should also run locked workspace build/tests, formatting, denied-warning
Clippy and architecture boundaries after all parallel writers finish. A useful
targeted mutation is to fold input case or replace UTF-16 encoding with a lossy
conversion and verify the corresponding named negative test fails. Such a
mutation has not been executed by this agent.

## Not tested and not determined

- No Windows build, filesystem, storage, DPI or monitor result is claimed.
  This provider has no display/native API interaction; full native persistence
  still needs Windows 10/11 filesystem evidence on named builds/storage.
- The root confinement, writer exclusion, revision/token registry, temporary
  lifecycle, publication, quarantine, backup recognition and durability protocol
  remain unimplemented by this slice.
- `GuidSource` lives in Infrastructure; implementing its trait in Shell would
  require a new dependency that this slice does not authorize. An architect/App
  handoff remains needed alongside the native identifier source.
- No legacy-file compatibility or App service integration run was performed.
- No claim is made that missing/network/cloud paths exist or are accessible.
  Key construction does not access them.

## Handoff shell-engineer-windows to architect and QA

- Context: R1-02 needed a concrete lookup-free `PathKeys` provider before native
  persistence and enumeration/drop integration.
- Done: bounded injective literal provider, nine named tests, minimal shell module
  export and this record.
- Not done: filesystem adapter, GUID composition, integration and verification.
- Contract/interface changed: none; implementation of `drape_core::ports::PathKeys`.
- How to verify: focused command above, then the sole QA workspace queue.
- Risks / surprises: conservative aliases remain distinct; key text is sensitive.
