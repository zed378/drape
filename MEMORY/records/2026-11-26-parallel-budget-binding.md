# Parallel coordinated budgets and temporary token binding

Date: 2026-11-26. Owner requested parallel implementation, maximum 20 assistant
turns per agent session. Existing branch and dirty changes are preserved. No
commit, merge, push or DONE is implied.

## Ownership and architect approval

The same two tasks remain WIP. R0-05 passes from `recovery_round` to
`recovery_next` (core-engineer), owning only
`crates/drape-core/src/recovery.rs` and its
[handoff](./2026-11-26-R0-05-budget-integration.md). R1-02 passes from
`persistence_round` to `persistence_next` (shell-engineer-windows), owning only
`crates/drape-shell-windows/src/config_publication.rs` and its
[handoff](./2026-11-26-R1-02-token-binding.md). `qa_next` alone executes the
sequential validation queue and owns the [evidence](./2026-11-26-parallel-budget-binding-qa.md).
Root owns task/continuity files and supplies architect review under ADR-029.

`recovery_next` ended at 20/20 turns; `persistence_next` ended at 19/20.
`qa_next` ended at 20/20 after starting a persisted sequential queue. A fresh
`qa_finish` session takes over that same queue without concurrent Cargo work,
checks full logs and final hashes, and completes the QA record. This handoff
preserves the per-session ceiling and the single active verification owner.

Architect approval precedes implementation. R0-05 consumes a ready coordination
prototype into the existing read-budget gate, deriving its transaction/authority
binding internally. Outstanding budget work must be fenced on relevant losses;
the wrapper must not issue ordinary recovery writes while that work is unresolved.
This remains a pure experimental sequencing integration under ADR-033, without
native effects, production capabilities or default retry limits. The original
copyable experimental kernel and caller-supplied committed counters do not
establish process-wide authority or durable provenance.

R1-02 wraps the existing lifecycle and publication gate in a bounded registry.
Private tokens bind registry instance, current writer generation and retained
temporary object identity. Every operation validates caller-supplied observed
root/object identities; exact expected bytes bind write admission. Released writers,
foreign tokens, duplicate object registration and resource exhaustion are rejected.
Indeterminate namespace state and retained identities survive writer changes in
the same registry. Native identity/confinement, actual filesystem operations,
revision tokens and cleanup remain separate prerequisites under ADR-030/031.

No new stack, schema, native strategy or product-scope choice is made. Graph tools
are unavailable; bounded RTK local reads are used. No installed skill applies to
these Rust state-machine changes. Authors write tests first and execute no
verification. QA runs RED before implementation and the final sequential queue
after author freeze; mutations require byte-exact restoration.

## Verification checkpoint

Architect source review accepts both bounded implementations. Six tests per
slice were written before implementation; initial RED was compile-only (four
missing-API errors for recovery and 17 missing-type errors for registry), with
no behavioral assertions executed. Focused GREEN passed 34 recovery tests and
30 publication tests. The sole sequential queue passed locked Release build,
format, 254 workspace tests and Core line coverage of 94.39% (recovery 97.92%).

Both approved behavioral mutations were rejected with exit 101 by
`budget_integration_losses_fence_pending_write_and_read` and
`temporary_registry_rejects_foreign_root_object_and_stale_writer`. Each file was
restored in `finally`, with `source_hashes_match=true` in the persisted result.
Initial Clippy exited 0 but reported a Slint build-script hard-link cache warning;
the boundary launcher initially failed before any tests because Cargo was missing
from PATH. `qa_finish` corrected that process environment and all 8 boundary tests
passed. A sequential Clippy rerun with `CARGO_INCREMENTAL=0` passed with no warnings
in its complete log. Final hashes still match both frozen sources. The
[QA record](./2026-11-26-parallel-budget-binding-qa.md) records exact commands,
initial issues and corrected outcomes. No source changes were needed for either
environment correction.

The implementation sessions ended at 20 and 19 turns; the first QA session at
20 and its fresh finalization session within 20, all within the owner ceiling.
The orchestrator verified 173 local links across the eight changed Markdown
files: none are broken. Global `git diff --check` identifies a preexisting
two-space Markdown line ending in `MEMORY/specs/R0-05-native-icon-recovery.md:7`,
outside this continuation's ownership; it remains preserved rather than being
silently tidied. Scoped whitespace checks cover this continuation's own files.
No acceptance item is waived and no new ADR is required.

Native recovery, authenticated coordination, filesystem durability, App/Guard
integration and Windows 10/11 VM evidence remain open. No user Desktop, Explorer,
registry or user-file mutation occurs. Both full tasks remain WIP.
