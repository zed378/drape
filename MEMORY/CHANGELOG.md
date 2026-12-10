# Changelog

Significant changes to the project, newest first. Coarser than [`MEMORY-INDEX.md`](./MEMORY-INDEX.md); every entry links to a record or an ADR.

Format loosely follows Keep a Changelog. Dates are absolute. There is no released version. Early C# code exists; Rust + Slint is the target from ADR-025, with implementation beginning at R0-02.

---

## Unreleased

### 2026-12-10 - Windows config adapter and startup load ([record](./records/2026-12-10-e90-codex-round10.md))

- **Added:** `drape_shell_windows::config_store::WindowsFileSystem` implementing the Core `FileSystem` port; `guid::new_guid`; `log_directory::{local_app_data, config_root}`; App loads config at startup after single-instance ownership.
- **Changed:** config root directory handles share write (never delete) access, so in-root renames work while the root stays protected.
- **Decision:** owner option A (2026-12-10): startup load may quarantine a corrupt config by rename.
- **Pending:** save/flush wiring, native acceptance evidence on named Windows 10/11 builds.

### 2026-12-10 - Guard serve hardening ([record](./records/2026-12-10-e80-codex-round9.md))

- **Changed:** Guard `--serve` requires `--generation` and `--challenge`, receives with a deadline via a bounded reader thread, and treats a broken pipe as closed.
- **Fixed:** the Guard pipe server disconnected on drop, discarding acknowledgements the client had not read yet.
- **Pending:** config load at startup is blocked on a non-mutating load path and a Windows `FileSystem` adapter.

### 2026-12-10 - Guard serve mode ([record](./records/2026-12-10-e70-codex-round8.md))

- **Added:** `drape-guard --serve --owner-pid --owner-created --session` with named pipe transport, validated owner identity and same-user check, restore mapped to Pending while recovery is unavailable. The App does not launch Guard.
- **Pending:** receive deadlines, per-launch generation/challenge, in-process pipe round-trip tests, config load at startup (R1-05).

### 2026-12-10 - Round 7 runtime wiring ([record](./records/2026-12-10-e60-codex-round7.md))

- **Added:** runtime tray (Settings, Restore desktop icons, disabled Re-enable icon hiding, Quit) drained on the UI loop; high-contrast preference at startup; lifecycle log written to the per-user log folder on shutdown; `UiHandle` and `run_with_started`; process identity validation; Guard server driver; Slint item grid view; pure Drape application service.
- **Pending:** Guard launch and native pipe serving, settings UI, Drape panels on the desktop, config load at startup, Windows interactive evidence, VM spike (Q-25).

### 2026-12-09 - Round 6 slices ([record](./records/2026-12-09-e50-codex-round6.md))

- **Added:** strict bounded `state.json` parse and canonical v1 serialization; owner-only Guard named pipe transport with bounded framing; pure Guard arm/heartbeat/restore state machine; translucent and high-contrast UI themes with `run_with`; tray context menu and event-loop waker; item grid model; save debouncer; rolling log sink over a store port.
- **Changed:** windows crate features Win32_Security_Authorization, Win32_System_IO, Win32_System_Pipes; `LogDate::file_name`; Cargo.lock unchanged.
- **Pending:** runtime wiring of tray, Guard transport, log sink and debouncer; Windows interactive evidence; VM spike (Q-25).

### 2026-12-09 - Owner decisions Q-19..Q-26 and round 5 slices ([record](./records/2026-12-09-e40-codex-round5.md))

- **Decided:** ADR-034 records the owner answers to Q-19..Q-26 (translucent MVP, <100 MB until measured, own tray wrapper, Velopack via P5-03, tabs/portals mapping, explicit rearm consent, VM spike before hiding, recovery record v1 with read-only legacy records).
- **Added:** App composition root wiring lifecycle, single-instance mutex and a bounded redacted log queue; Shell_NotifyIconW tray wrapper; high-contrast capability; recovery record v1 validation; Guard IPC frame codec; rearm consent tokens; VM-only spike harness and runbook under `spikes/r0-05-icon-recovery`.
- **Changed:** windows crate feature Win32_System_LibraryLoader; Cargo.lock unchanged (spike has its own lockfile).
- **Pending:** runtime tray registration, log file sink (R1-05), Guard transport, VM spike measurements, interactive Windows evidence.

### 2026-12-09 - R0-07 and R0-09 first implementation slices ([record](./records/2026-12-09-e30-codex-round4.md))

- **Added:** R0-09 lifecycle coordinator (restore before config/log flush), typed tray command router, redacted log events with 14-day retention planner and bounded queue, session-scoped single-instance mutex owner.
- **Added:** R0-07 reference-only drop payload validation, RAII OLE drop-target registration over borrowed windows, read-only high-contrast reader, stale-completion window generation guard, keyboard Drape chooser model.
- **Changed:** windows crate features add Ole, RemoteDesktop, Security, Threading, UI_Accessibility and UI_WindowsAndMessaging; Cargo.lock unchanged.
- **Pending:** wiring into `main`, tray API choice (Q-21), Guard protocol, interactive Windows evidence.

### 2026-12-09 - Round 3 coverage and R0-07/R0-09 draft specs ([record](./records/2026-12-09-e20-codex-round3.md))

- **Added:** draft specs for R0-07 (renderer, transparency, accessibility, drops) and R0-09 (lifecycle, tray, resources), pending review; Q-19..Q-22 stay open.
- **Added:** seven regressions across R0-05, R0-06, R0-08, R1-01, R1-02 and R1-03; all passed on existing code (coverage, no behaviour change).
- **Process:** owner instructed a 10-agent round with direct merge to main, overriding the WIP limit of 3 for this round.

### 2026-12-09 - Hook disable fix and owned icon pixels ([record](./records/2026-12-09-e10-codex-next-round.md))

- **Fixed:** a disabled or shut-down hook callback no longer reads the deferred mouse message before forwarding (R0-08).
- **Added:** `ShellIconResponse::into_icon_bitmap` converts worker results to owned `IconBitmap` with an explicit alpha policy (R0-06).
- **Added:** host-loss suspension regression in the recovery prototype (R0-05).
- **Pending:** native evidence and independent review; no task DONE.

### 2026-12-09 - Timestamp precision, DIB normalization and replay coverage ([record](./records/2026-12-09-e00-codex-parallel-continuation.md))

- **Fixed:** duplicate memberships whose `missingSince` differs below millisecond precision now load read-only instead of writable (R1-02).
- **Added:** pure `icon_pixels` normalization from bottom-up shell DIBs to top-down straight-alpha Bgra8, not yet wired (R0-06).
- **Added:** regression for replayed cleanup acknowledgements in the recovery prototype (R0-05).
- **Verification:** format, warning-denied Clippy, 310 workspace tests and 8 boundary tests pass. Native evidence and independent review pending.

### 2026-11-30 - Snapshot identity and native path admission ([record](./records/2026-11-30-d00-parallel-continuation.md))

- **Fixed:** pure recovery rejects zero-owner snapshots before adopting authority, terminal Safe or supersession evidence.
- **Fixed:** icon worker rejects empty, NUL-containing and oversized UTF-16 paths before queue admission, matching the native probe policy.
- **Verification:** compiled RED/GREEN, independent source review, 39 recovery/14 icon-worker tests, two rejected mutations with exact restoration, locked Release/format/warning-denied Clippy, 319 workspace tests, 122 recovery-feature shell tests, 8 architecture boundaries and 95.65% Core line coverage. See [final QA](./records/2026-11-30-d05-final-qa.md).
- **Pending:** native recovery/filesystem/provider/UI integration and supported Windows matrix; full task statuses remain WIP.

### 2026-11-30 - Acquisition failure fencing and icon admission ([record](./records/2026-11-30-b00-parallel-continuation.md))

- **Fixed:** retained acquisition-time succession now fences failed or indeterminate acquisition replies before retry in the pure recovery prototype.
- **Fixed:** impossible native icon sizes, stride overflow and insufficient requested byte budgets are rejected before occupying the worker queue.
- **Verification:** tests-first RED/GREEN, independent source review, 37 recovery and 12 icon-worker tests, 315 workspace tests, 120 recovery-feature shell tests, 8 architecture boundaries, locked Release/format/warning-free Clippy, 95.38% Core lines and two rejected mutations with exact source restoration. See [final QA](./records/2026-11-30-b04-final-qa.md).
- **Pending:** full native recovery/filesystem/provider/UI integration and the supported Windows matrix; no production icon hiding or full-task completion is claimed.

### 2026-11-30 - Ten-agent recovery, native reader and icon requests ([record](./records/2026-11-30-ten-agent-continuation.md))

- **Fixed:** accepted Superseded state remains visible-only through recovery owner mediation and later record regression.
- **Added:** experimental read-only Windows current-config reader with bounded reads, fallible byte buffers, explicit error distinctions and native negative fixtures.
- **Added:** bounded non-blocking icon requests with owned result handles, cancellation and abandonment; terminal cancellation disconnects late pixel results.
- **Verification:** compiled tests-first regressions and source review recorded; final focused suites, mutations and serial workspace gates are tracked in the final QA record.
- **Pending:** native production confinement including DOS drive mapping, atomic writes/backups/quarantine, App/Guard and provider/UI integration, supported Windows matrix and full task acceptance.

### 2026-11-27 - Permanent Safe and owned temporary cleanup ([record](./records/2026-11-27-parallel-next.md))

- **Fixed:** accepted Safe remains terminal through live/uncertain-owner mediation and later phase regression in the pure recovery prototype.
- **Added:** shell-local temporary cleanup reservations validate live ownership, share publication admission, retain uncertain evidence and preserve removed-object tombstones.
- **Verified:** tests-first regressions, 44 recovery and 42 publication tests, 276 workspace tests, 8 architecture boundaries, locked Release/format/warning-free Clippy, 95.28% Core line coverage and two rejected behavioral mutations with exact source restoration.
- **Pending:** native adapters, App/Guard integration and supported Windows matrix; R0-05/R1-02 remain WIP.

### 2026-11-27 - Terminal cleanup owner mediation and unchanged publication proof ([record](./records/2026-11-27-parallel-resumed.md))

- **Fixed:** the experimental recovery prototype processes a fresh live/uncertain owner before retrying retained Safe cleanup.
- **Fixed:** the shell-local BeforeMutation classifier requires operation-specific unchanged source/destination evidence before releasing publication admission.
- **Verified:** compiled tests-first RED/GREEN, 42 recovery tests, 38 publication tests, 270 workspace tests, 8 architecture boundaries, 95.06% Core line coverage, locked Release/format/warning-free Clippy and two rejected behavioral mutations with exact-byte restoration.
- **Pending:** native recovery/filesystem adapters, App/Guard integration and supported Windows matrix; both full tasks remain WIP. No commit or merge is implied.

### 2026-11-26 - Recovery retry and publication-byte admission ([record](./records/2026-11-26-parallel-coordinated-publication-final-qa.md))

- **Fixed:** the experimental R0-05 prototype now reacquires authority only for an explicit stopped Restore retry; HostLost and ExternalChange keep their specialized routes.
- **Added:** the R1-02 temporary registry compares observed bytes with retained expected bytes before it reserves publication.
- **Verified:** 261 workspace tests, 8 architecture boundaries, 92.67% Core line coverage, locked Release/format/warning-free Clippy, and two rejected behavior mutations with exact source restoration.
- **Pending:** these pure/shell-local slices do not implement native recovery or filesystem adapters, App/Guard integration, or the Windows 10/11 matrix; both tasks remain WIP.

### 2026-11-26 - Coordinated recovery budgets and temporary token binding ([record](./records/2026-11-26-parallel-budget-binding.md))

- **Added:** experimental R0-05 sequencing integration derives budget transaction/authority from a settled coordination handoff and fences outstanding work on relevant losses.
- **Added:** bounded R1-02 temporary registry validates instance/root/object/writer-generation provenance and expected bytes around the one-shot lifecycle; unresolved namespace state survives writer changes.
- **Verified:** 34 recovery tests, 30 publication tests, 254 workspace tests, 8 boundary tests, 94.39% Core line coverage, locked Release/format and warning-free nonincremental Clippy. Two behavioral mutations failed their named regressions, with exact-byte restoration. See [QA evidence](./records/2026-11-26-parallel-budget-binding-qa.md) for the corrected PATH/cache checks.
- **Pending:** full recovery/native filesystem adapters, App/Guard integration and Windows 10/11 VM acceptance; both full tasks remain WIP. Implementation sessions stayed within 20 turns; sole QA used a fresh bounded session to finish its existing sequential queue.

### 2026-11-26 - Recovery read budgeting and temporary lifecycle prerequisites ([record](./records/2026-11-26-parallel-recovery-temporary.md))

- **Added:** an isolated R0-05 recovery-read gate that reserves durable episode/lifetime counters before a read handoff, checks caller-supplied bounds and monotonic elapsed time, and stops on uncertain commits. It is not connected to recovery production flow.
- **Added:** an R1-02 one-shot temporary lifecycle that requires a complete write and acknowledged sync before publication admission, consumes publication eligibility and preserves a stopped state on abandonment or uncertainty.
- **Verified:** focused recovery (28) and publication (24) tests, 242 workspace tests, 8 architecture boundary tests, 93.82% Core line coverage, locked Release/format/Clippy and two rejected load-bearing mutations with exact-byte restoration. See the [QA record](./records/2026-11-26-parallel-recovery-tokens-qa.md).
- **Pending:** full recovery protocol/native filesystem implementation, App/Guard integration, process-death handling, durability evidence and Windows 10/11 acceptance. Both tasks remain WIP.

### 2026-11-26 - Durable recovery handoff and publication admission ([record](./records/2026-11-26-parallel-protocol-publication.md))

- **Fixed:** the experimental recovery kernel retains the downstream recovery handoff after a definitely failed suspension write only when fresh valid durable recovery evidence exists; absent/rejected/fenced evidence cannot be reused.
- **Added:** a shell-local publication gate and consuming borrowed attempt; indeterminate or abandoned attempts block later admission. This implements policy only, without native mutation or a reconciliation shortcut.
- **Verified:** tests-first RED, 22 recovery tests, 18 publication tests, 230 workspace tests, 8 architecture boundary tests, Core line coverage 90.34%, locked Release/format/Clippy, and two rejected load-bearing mutations with byte-exact restoration. See the [QA record](./records/2026-11-26-parallel-protocol-publication-qa.md).
- **Pending:** complete recovery/native filesystem adapters, production composition and Windows 10/11 acceptance remain open.

### 2026-11-26 - Duplicate recovery and publication evidence follow-up ([record](./records/2026-11-26-parallel-follow-up.md))

- **Fixed:** duplicate Restore preserves the experimental recovery kernel's pending suspension write and settled handoff; loss events keep their distinct interruption routes.
- **Added:** pure shell publication/quarantine outcome classification under the existing Windows adapter specification; unknown outcomes and contradictory evidence fail closed. No native filesystem call or visibility operation is added.
- **Verified:** 16 focused recovery tests, 14 classifier tests, 220 workspace tests, 8 boundary tests, locked Release/format/Clippy and two rejected load-bearing mutations with exact-byte restoration; Core line coverage 92.28%. Exact commands, named tests and limits are in the [QA record](./records/2026-11-26-parallel-follow-up-qa.md).
- **Pending:** the complete recovery machine, native filesystem adapter, App/Guard integration and Windows 10/11 matrix. These bounded slices do not complete either full task.

### 2026-11-26 - Bounded parallel recovery and persistence continuation ([QA record](./records/2026-11-26-parallel-continuation-qa.md))

- **Added:** experimental pure recovery coordination under ADR-033, scoped to acquisition, mediation, fencing and cleanup; no visibility commands or App/Guard wiring.
- **Added:** Windows literal UTF-16 path-key provider for the existing `PathKeys` contract, without filesystem lookup or case/Unicode normalization.
- **Verified:** locked Release build, format, denied-warning Clippy, workspace tests, 8 boundary tests and two load-bearing mutations; Core line coverage 91.65%. The linked QA record names tests and environment limits.
- **Pending:** full recovery protocol review, native filesystem implementation and Windows matrix. Neither task is DONE.

### 2026-11-26 - R0-05 recovery specification revision ([record](./records/2026-11-26-R0-05-spec-revision.md))

- **Changed:** closed state machine, record validation matrix and restart rules for icon recovery; uninstall wording aligned with [ADR-032](./DECISIONS.md).
- **Open:** after a fifth round, one safety and three Core review findings, owner questions Q-24 to Q-26 and all native evidence. The spec is not accepted.

### 2026-11-26 - R1-02 persistence service ([record](./records/2026-11-26-R1-02-persistence-service.md))

- **Added:** lossless schema-1 load and save with bounded parsing, quarantine, backup recovery and pruning, verified against the filesystem fake; `PathKeys` port.
- **Fixed:** middle, X-button and wheel messages break a click sequence; the icon doc comment no longer promises an error on a cache miss; the icon worker is testable and stops polling.
- **Pending:** native filesystem adapter, application wiring and Windows evidence.

### 2026-11-26 - Icon worker and deferred callback read ([record](./records/2026-11-26-parallel-r0-06-r0-08-worker-callback.md))

- **Added:** bounded serial shell icon worker returning raw DIB data; callback data read only after the hook code check. Native integration and Windows VM evidence remain pending.

### 2026-11-26 - R1-01 configuration store contract ([record](./records/2026-11-26-R1-01-config-store-contract.md))

- **Added:** platform-free `ConfigStore` port, a shared save gate that refuses stale, read-only and indeterminate saves, and a scripted fake.
- **Reviewed:** different-role architect review; open findings on other slices are in the [cross-review](./records/2026-11-26-claude-cross-review.md). No native store or Windows behaviour is claimed.

### 2026-11-26 - Bounded shell adapter QA checkpoint ([record](./records/2026-11-26-parallel-r0-06-r0-08-follow-up.md))

- R0-06 metadata-to-snapshot and R0-08 callback-policy slices pass focused and workspace QA. The callback reset-order test now observes the enable Reset before a later sample; both tasks remain partial until native integration and Windows VM evidence.

### 2026-11-26 - Metadata budget and pure consumer follow-up ([record](./records/2026-11-26-parallel-r0-06-r0-08-follow-up.md))
- **Fixed:** every observed metadata entry consumes scan budget before filename validation; pre-context hook samples are discarded before recognition.
- **Added:** explicit serialized consumer cancellation/reset and final enabled/generation revalidation coverage.
- **Verified:** independent QA, 99 workspace tests, three behavioral guard mutations, locked Release, formatting and denied-warning Clippy. Native performance, hook installation and Windows matrix remain pending.

### 2026-11-26 - Parallel continuation validation ([record](./records/2026-11-25-autonomous-continuation.md))
- **Verified:** filesystem fake and pure hook-state subsets; Release, format, Clippy, 88 tests, seven architecture checks, 89.27% Core coverage and offline dependency audit pass.
- **Clarified:** concurrent discontinuity ordering and consumer stale-intent checks; native hook and VM evidence remain pending.

### 2026-11-25 — Passive enumeration and persistence contracts ([record](./records/2026-11-25-enumeration-persistence-contracts.md))
- **Added:** bounded read-only Windows desktop metadata enumeration and platform-neutral root-confined filesystem contract declarations.
- **Pending:** sequential QA results, native enumeration matrix, comparison-key integration, lossless config parser/service and native filesystem adapter.

### 2026-11-25 — Icon cache and snapshot continuation ([record](./records/2026-11-25-icon-cache-validation-continuation.md))
- **Added:** worker-owned icon LRU cache with pixel-byte and entry-count limits, size/revision keys, atomic oversize rejection and item invalidation.
- **Reviewed:** immutable snapshot domain values and actual legacy JSON spellings/timestamp precision as persistence-fixture prerequisites.
- **Pending:** final sequential QA results in the record; native enumeration, hydration/alpha, Windows matrix and runtime cache integration remain unverified.

### 2026-11-25 — Parallel Rust layout and host diagnostics ([record](./records/2026-11-25-parallel-layout-host-continuation.md))
- **Added:** pure monitor-relative layout, snap and recovery development over the reviewed domain subset, plus an isolated safe Slint native-handle diagnostic.
- **Verified locally:** locked Release build, formatting, denied-warning Clippy, 38 workspace tests, 86.75% Core coverage, a real no-drift mutation check and current advisory/licence/source audit; sole QA records named evidence.
- **Probe verified locally:** isolated locked/offline Release, format, Clippy, two CLI tests and compiled help/rejected-mutation arguments; no GUI launch.
- **Pending:** real Windows desktop hosting/recovery, persisted-layout integration, interactive matrix and merge.

### 2026-11-25 — Rust workspace baseline ([record](./records/2026-11-25-R0-02-rust-workspace.md))
- **Added:** seven-crate workspace, pinned Rust/Slint and lockfile, compiled baseline UI with attribution, minimal contracts and renderer-independent CLI routing.
- **Verified:** actual Cargo boundaries and forbidden dev/build/optional dependency mutations; final build/test evidence is recorded in the task record.
- **Fixed:** Visual Studio component discovery and Slint-generated unsafe isolation (ADR-028).
- **Unavailable:** native desktop integration and recovery; Guard cannot announce readiness. No legacy source retirement or release claim.

### 2026-11-25 — Multi-specialist documentation review ([record](./records/2026-11-25-R0-01-specialist-documentation-review.md))
- **Reviewed:** architecture/engineering, Windows/security and QA/release/UI specialists with disjoint ownership and final cross-document passes.
- **Fixed (ADR-026):** recovery ownership/liveness/IPC, native callback/handle/COM contracts, last-committed durability, keyboard-only entry, destructive shell verbs, full test matrix, Rust release/update acceptance and future-platform recovery gates.
- **Added:** Q-23 feature representation/specification prerequisite; review evidence and whole-set checks.
- **Removed:** irrelevant plugin dashboard/savings/footer and unavailable-command mandates, inaccurate active support/durability claims and leftover .NET tooling assumptions. Historical evidence retained.
- **Not implemented:** no source/build/CI change, application test, runtime safety result, commit/PR or merge.

### 2026-11-25 — Rust + Slint target, documentation only ([record](./records/2026-11-25-R0-01-rust-slint-documentation.md))
- **Decided (ADR-025):** owner selects Rust + Slint, no WebView/browser engine; RAM/performance/memory safety/distribution size priorities.
- **Changed:** active architecture/standards/testing/release/UI/platform docs, roadmap/task dependencies and agent guidance; fresh R0/R1 replacement tasks; legacy C# cards/specs/runbooks/baselines labelled historical.
- **Clarified:** Guard readiness and durable intent before hiding; restore independent of config/log success; Slint licence/attribution separate from Drape MIT; schema 1 compatibility preserved.
- **Not implemented/tested:** no Rust workspace, source port/removal, build/config/CI changes or application tests. Q-19–Q-22 and independent documentation review remain open.

### 2026-10-10 — Windows 10 22H2 is the minimum supported OS ([record](./records/2026-10-10-windows-10-minimum-and-platform-minimums.md))
- **Decided (ADR-023):** owner: Windows 10 22H2 (build 19045) is the minimum and fully supported; Windows 11 is the primary dev target. Assistant: macOS 14, Ubuntu 22.04/Debian 12, Android 12, iOS 18, with a distribution channel per platform.
- **Added:** risk PR-9, backlog B-10/B-11, a minimum-OS-and-distribution table in the platform document.
- **Changed:** Windows 10 is now a release gate, not best effort.

### 2026-10-10 — Every remaining open question answered; README and LICENSE added ([record](./records/2026-10-10-remaining-questions-readme-licence.md))
- **Decided (ADR-022):** direct distribution (GitHub Releases + Velopack + winget), Windows 10 best effort until 12 Oct 2027, x64 only in v1.0, Guard required from the MVP, update checks off by default, id-ID/en-US only, GitHub Actions, one Drape per item, no virtual items, own look.
- **Added:** root `README.md`, `LICENSE` (MIT).
- **Changed:** mobile minimums now follow Avalonia support tiers (Android 12+, iOS 18+).
- **Not verified:** research from web pages only; nothing run.

### 2026-10-10 — Owner decisions: MIT, final name, Windows first, `Fence` renamed to `Drape` ([record](./records/2026-10-10-owner-decisions-licence-name-rename.md))
- **Decided:** MIT licence, free (ADR-019); name "Drape" final but not trademark-searched; Windows first (ADR-014 confirmed); mobile is a companion shortcut-group app, last in the queue (ADR-021).
- **Changed:** every `Fence*` identifier is now `Drape*` (ADR-020, supersedes ADR-016); naming rule CS-10 handles the namespace clash.
- **Closed:** Q-02, Q-03, Q-15, Q-16, Q-17.
- **Not verified:** documents only; nothing compiled.

### 2026-10-10 — Documentation restructured and translated to English ([record](./records/2026-10-10-docs-restructure-and-translation.md))
- **Changed:** all documentation moved from Indonesian to English (ADR-013) and into the layout of the reference repository (ADR-018): `docs/` by category, ADRs in `MEMORY/DECISIONS.md`, `TASKS/` as `PROGRESS` + `BACKLOG` + `PHASE-n`, task IDs `Pn-nn`, `AGENT.md` renamed `AGENTS.md`.
- **Changed:** the stack is recorded as C# / .NET 10 / Avalonia, cross-platform (ADR-012); v1.0 is Windows only and other platforms are Phase 6 (ADR-014).
- **Added:** `docs/PLATFORM/01-PLATFORM-SUPPORT.md`, Phase 6, task P2-13, ADR-012 to ADR-018, open questions Q-15 to Q-18.
- **Fixed (documents only):** several contradictions and layer violations, listed in the record. The name rationale for "Drape" was corrected (ADR-001).
- **Removed:** `docs/adr/`, `TASKS/BOARD.md`, `TASKS/DONE.md`, the M0-M5 task files and the old Indonesian `MEMORY/` files (content merged).
- **Not verified:** nothing was built or run, and no platform claim was tested.

### 2026-10-09 — Planning phase begins ([record](./records/2026-10-09-project-setup.md))
- **Added:** project structure (`docs/`, `MEMORY/`, `TASKS/`, `CLAUDE.md`, agent file), the first set of documents (in Indonesian), five ADR files, task files M0-M5, decisions D-001 to D-011 (now ADR-001 to ADR-011) and open questions Q-01 to Q-14.
- No code, no repository history, no solution.

## 2026-11-25 — Parallel Rust continuation (local work)

- R0-03 adds sequential Windows Rust CI, negative quality-gate probes, coverage/security policy and pinned helper tools; cargo-deny compatibility with current CVSS 4.0 advisory data requires the 0.21.0 helper update.
- R1-01 adds validated platform-free domain data, explicit reference-only repairs, bounded owned icon pixels, neutral synchronous enumeration/icon ports and deterministic fakes. Native/recovery/filesystem contracts and full parity remain deferred acceptance.
- ADR-029 records the owner-requested parallel implementation and exclusive sequential QA execution policy. See the parallel continuation and QA records for verification and remaining limits; no merge, DONE or native recovery claim.
