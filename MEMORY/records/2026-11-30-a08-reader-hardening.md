# R1-02 fallible native read allocation and protection regressions

Date: 2026-11-30. Role: shell-engineer-windows, agent a08_reader_hardening,
8 of the ten owner-requested sessions. This session continues a03's read-only
reader after a06 requested changes. Source ownership is limited to
`crates/drape-shell-windows/src/config_filesystem.rs` and this record; root owns
shared task, index and changelog updates. Existing dirty changes are preserved.
No commit, merge, push, capability change or DONE status is implied.

## Reviewed scope

Reviewed CLAUDE, the R1-02 card and persistence specification, data model,
Windows integration, security, coding standards, testing/migration guidance,
and the a01/a03/a06 handoffs. Graph tools are unavailable in this catalog, so
bounded RTK fallback source reads were used. The experiment remains read-only,
requires an explicit isolated or Drape-owned root, selects no backup layout,
implements no FileSystem mutation authority and is not wired into App/Guard.

## Tests-first evidence

Before production changes, added a test-only allocation seam preserving the
old infallible `reserve_exact` policy and the regression
`read_allocation_capacity_overflow_returns_typed_error_without_panicking`.
The test requests `usize::MAX` capacity and catches the deterministic capacity
panic; no actual huge allocation or huge sparse-file fixture is required.

Sole QA a07 independently confirmed compiled behavioral RED: one test failed
with exit 101 at the intended assertion, `capacity overflow must return a typed
error`, after catching the capacity-overflow panic. Compilation succeeded.
QA evidence is in `.tmp/a07-qa/reader-allocation-red.log` and its JSON record.
Only after that explicit result did this author change the production reader.

## Implementation

Observed file size is converted with `usize::try_from`. Initial buffer capacity,
each buffer growth and the exact-byte revision copy use `reserve_read_bytes`.
It rejects checked-length overflow or capacity beyond `isize::MAX` as TooLarge,
then uses `try_reserve_exact`, mapping allocator refusal to Unavailable.
Copies/extension occur only after sufficient capacity is established. There is
no infallible file-controlled `with_capacity` or `bytes.clone()` in read_current.
The existing caller byte limit, one-byte EOF probe, cancellation, stable-handle
metadata comparison and exact revision bytes remain intact.

Added native negative regressions on exclusively created synthetic fixtures:

- `native_read_conflicting_writer_is_distinct_and_recovers_after_close`
  expects Conflict while a content-writer handle is open, exact bytes unchanged,
  and a successful read after that handle closes.
- `native_reader_retains_root_against_rename_delete_until_drop` attempts only
  fixture-root rename/delete, expects refusal while the reader lives, and proves
  rename/removal of that empty fixture directory after Drop.
- `native_read_rejects_directory_leaf_without_changing_it` rejects a directory
  named config.json and explicitly removes that known fixture after reader Drop.

The existing hardlink-refusal, literal-root, cancellation and exact byte-bound
tests are retained. No real user file, config, Desktop item, icon visibility,
Explorer, registry or system process is changed. This author executed no test,
build, rustfmt, Clippy, coverage, mutation or native verification command.

## Handoff and remaining blockers

Source is frozen for a09 independent source review and sole final QA a10.
QA has the explicit scoped rustfmt handoff for this module/shell crate, followed
by `rtk proxy scripts/cargo-windows.cmd test -p drape-shell-windows --locked
config_filesystem::tests`, the allocation regression mutation with exact-byte
backup/finally/hash restoration if selected, and integrated locked gates.
No post-change passing test is claimed by the author. This session hands off
within the 20-assistant-turn ceiling.

a09 identified an additional production-confinement blocker: fixed NTFS drive
type is not proof that a drive-letter path starts at the physical volume
boundary. SUBST/DOS aliases can hide intermediate ancestors and their mappings
are not pinned by ordinary retained directory handles. The current reader opens
the textual root again for each leaf and compares volume, not a final root-bound
path/object. An initial QueryDosDevice check alone would not pin a mapping across
the later open. This session does not claim to resolve that race. Keep production
admission/capability/App use disabled pending a reviewed physical-root binding
or equivalent handle-relative design, explicit unsupported-alias handling and
appropriate evidence. Module documentation records the limitation.

Symlink/reparse leaf and ancestor fixtures, DOS alias rebinding, allocation
failure injection beyond deterministic capacity rejection, process/filter-driver
interference, storage durability and the Windows 10/11 filesystem/DPI/monitor
matrix remain untested. No unsupported fixture is counted as a passed test.
The data-model subdirectory versus native-spec flat backup/quarantine layout
contradiction is unchanged. Neither this source change nor unit-test success
would close full native confinement, persistence or R1-02 acceptance.
