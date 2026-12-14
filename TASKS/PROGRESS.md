# Progress

Single status board. Updated 2026-12-11 after Codex round e90 and owner answers in [ADR-034](../MEMORY/DECISIONS.md); architecture per [ADR-025](../MEMORY/DECISIONS.md). Target: Rust + Slint. The owner authorised Rust implementation continuation on 2026-11-25. R0-02 establishes the workspace; legacy source/CI remain preserved.

## Current state

The owner authorized commit, merge to main and push of the reviewed accumulated baseline on 2026-11-25. See the [integration record](../MEMORY/records/2026-11-25-main-integration.md). REVIEW rows below retain unfinished acceptance; earlier local/unmerged wording describes the validation checkpoint rather than a prohibition on this authorized integration.

Early C#/.NET/Avalonia code and spike harnesses remain. Previous board reported 98 tests (71 Core, 14 Infra, 7 architecture, 6 UI); not rerun here and not Rust evidence. Legacy P0/P1 status tables sometimes disagree with that board; they are frozen as historical snapshots, not active assignments. The Rust baseline starts with fresh R0/R1 IDs in [RUST-MIGRATION](./RUST-MIGRATION.md).

Legacy P1-04 partial UI and P0-03–P0-07 VM-pending harnesses are superseded as active work by Rust replacement tasks. Their source, specs, runbooks and dated records are preserved. No legacy task ID is reused or relabelled as Rust DONE. Old VM ZIPs require .NET and cannot validate Slint.

## Status summary (2026-12-11)

Latest integrated round: Codex e90 (round 10) on main at 78cb8ae. Format, warning-denied Clippy, 564 workspace tests and 8 boundary tests pass on a Windows 11 host ([e90 record](../MEMORY/records/2026-12-10-e90-codex-round10.md)). The App loads `%LOCALAPPDATA%\Drape\config.json` at startup after owner acquisition, may quarantine a corrupt config by rename (owner option A, 2026-12-10) and continues in degraded mode. Production icon hiding stays disabled (Q-25).

Still pending:

- Manual run of `cargo run -p drape-app` on a named Windows build; the App has not been run against a real config.
- R0-04 full panel host and Windows matrix.
- R0-05 / Q-25 VM spike in a checkpointed Windows 10/11 VM, run by the owner (never on the dev PC).
- Optional save/flush wiring of `DrapeService` to the config store (R1-05).
- Hosted Actions for R0-03 and independent reviews/merge acceptance for REVIEW rows.

## In progress (WIP limit 3; owner override for parallel Codex rounds since 2026-12-09)

The owner asked for up to 10 parallel Codex agents (max 20 actions each) on 2026-12-09, which overrides the three-task limit for those rounds. Detailed status per card is in [RUST-MIGRATION](./RUST-MIGRATION.md).

| ID | Work | Owner | Started |
|---|---|---|---|
| R0-05 | Recovery record v1, Guard IPC codec, pipe transport, `--serve` mode with deadlines and per-launch generation/challenge, process identity (e40–e80); App does not launch Guard yet; VM spike pending (Q-25) | core-engineer (Codex) | 2026-11-30 |
| R0-06 | Pure DIB normalization and owned IconBitmap conversion (e10), cache/enumeration (e20); native pixel semantics, provider/UI and VM matrix pending | shell-engineer-windows (Codex) | 2026-11-30 |
| R0-07 | Spec accepted 2026-12-09; drop validation, OLE RAII, high-contrast reader/capability, window-generation guard, Drape chooser, translucent/high-contrast themes (e30–e50); interactive renderer/UIA/OLE matrix not run | ui-engineer / shell-engineer-windows (Codex) | 2026-12-09 |
| R0-08 | Disabled callbacks no longer read deferred input (e10), hook state (e20); native WH_MOUSE_LL and VM matrix pending | hook-consumer (Codex) | 2026-12-09 |
| R0-09 | Spec accepted 2026-12-09; lifecycle, single instance, tray (own Shell_NotifyIconW, Re-enable hiding disabled), redacted log sink and per-user log folder run in App (e30–e60); resource measurements not run | ui-engineer / shell-engineer-windows (Codex) | 2026-12-09 |
| R1-04 | Pure item grid model and Slint `ItemGridView` (e50/e60); panel host and native drops pending | ui-engineer (Codex) | 2026-12-09 |
| R1-05 | Save debouncer, rolling log sink, pure `DrapeService` with degraded mode (e50/e60); startup config load with quarantine (e90); save/flush wiring pending | ui-engineer / core-engineer (Codex) | 2026-12-09 |

## Review

| ID | Work | Owner | Status |
|---|---|---|---|
| R1-02 | Windows `FileSystem` adapter for the config store (writer lock, bounded reads, temporaries, CreateNew/Replace publication, quarantine, backup removal; shared write on root handles) plus read-only reader and fixtures (partial) | shell-engineer-windows / core-engineer | [e90](../MEMORY/records/2026-12-10-e90-codex-round10.md): format/Clippy, 564 workspace tests; Windows 10 run, helper-process writer exclusion and legacy-file compatibility run pending |
| R1-01 | Domain models, neutral ports, snapshot, filesystem fake, ConfigStore contract and fake (partial) | core-engineer | [ConfigStore record](../MEMORY/records/2026-11-26-R1-01-config-store-contract.md): architect review ACCEPT, 126 workspace tests, 7 boundary tests; native port contracts and R1-02 dependency decision pending |
| R0-04 | Slint native-handle diagnostic (partial spike) | shell-engineer-windows | Isolated locked Release/format/Clippy and 2 CLI tests pass; architect/QA static review passed; full native hosting and Windows matrix pending |
| R0-03 | Rust CI and quality gates | release-engineer | QA/static review and local gates passed; integrated on main; hosted Actions pending |
| R1-03 | Pure layout, snap and monitor recovery | core-engineer | 14 new tests, no-drift mutation and integrated gates pass; persistence/native integration and full prerequisites pending |
| R0-01 | Rust + Slint documentation baseline | architect | Specialist documentation review complete; merge pending |
| R0-02 | Rust workspace, contracts and dependency/licence baseline | architect | Local release/format/Clippy, 8 Rust and 6 architecture tests pass; independent implementation review/merge pending |

[Original change record](../MEMORY/records/2026-11-25-R0-01-rust-slint-documentation.md). The owner explicitly requested specialist agents on 2026-11-25; architecture, Windows/security and QA/release/UI reviewers have disjoint document ownership. They review one task, not three new implementation tasks.

Testing policy for this owner-authorised continuation: one active dedicated QA agent runs a sequential validation queue. Implementation agents do not execute verification commands. The reviewed baseline is integrated on main; R0-02 retains REVIEW until its task-specific independent acceptance is recorded. No commit or DONE status is implied for this continuation.

2026-11-26 continuation (historical; see the status summary above for current state): R0-06 adds a bounded STA icon worker that intentionally returns raw DIB data pending verified pixel semantics; R0-08 defers callback-data reads for negative hook codes and contains adapter panics while forwarding. Both passed sequential QA and remain partial pending native integration and VM evidence. R1-01 remains partial: the ConfigStore contract is [added and reviewed](../MEMORY/records/2026-11-26-R1-01-config-store-contract.md). R1-02 started under [ADR-031](../MEMORY/DECISIONS.md) and its [service](../MEMORY/records/2026-11-26-R1-02-persistence-service.md) is in REVIEW against the fake. A [cross-review](../MEMORY/records/2026-11-26-claude-cross-review.md) lists open findings. R0-05's recovery spec was [revised](../MEMORY/records/2026-11-26-R0-05-spec-revision.md) under ADR-032 and is not yet accepted; native API and VM evidence remain open. See the [current parallel continuation record](../MEMORY/records/2026-11-26-parallel-r0-06-r0-08-worker-callback.md), the [earlier bounded-adapter record](../MEMORY/records/2026-11-26-parallel-r0-06-r0-08-follow-up.md) and [prior continuation evidence](../MEMORY/records/2026-11-25-autonomous-continuation.md).

## Next work

Codex round e90 (2026-12-10): six scopes. Owner decision (option A): startup
load follows the data-model spec and may quarantine a corrupt config by rename.
Added the Windows `FileSystem` adapter for the Core config port and wired a
startup load of `%LOCALAPPDATA%\Drape\config.json` into `DrapeService` after
owner acquisition. The root directory handles now share write access so
renames inside the root succeed. 564 workspace tests pass. Save/flush wiring
and native acceptance on named Windows builds remain open. See the
[e90 record](../MEMORY/records/2026-12-10-e90-codex-round10.md).

Codex round e80 (2026-12-10): Guard serve now has receive deadlines, a
per-launch generation and challenge, and in-process pipe round-trip tests
(27 Guard tests, 523 workspace tests). The pipe server no longer disconnects on
drop, which had discarded the final DisarmAck. Read-only config load is blocked:
`JsonConfigStore::load` can quarantine corrupt input and no Windows adapter
implements Core `FileSystem`. Both need a design decision before startup load.
See the [e80 record](../MEMORY/records/2026-12-10-e80-codex-round9.md).

Codex round e70 (2026-12-10): two scopes. Guard gained a `--serve` mode that
accepts one validated owner over the pipe; the App still never launches it.
The read-only config load workstream was rejected (did not compile, no real
store) and stays open for R1-05. 516 workspace tests pass. See the
[e70 record](../MEMORY/records/2026-12-10-e70-codex-round8.md).

Codex round e60 (2026-12-10): six scopes under the standing owner instruction.
App now starts the tray (menu with Re-enable icon hiding disabled), reads
high-contrast preferences and writes the lifecycle log to the per-user log
folder at shutdown. Added process identity validation, the Guard server driver,
the Slint item grid view and a pure Drape application service. 514 workspace
tests pass. Guard is still not launched and still refuses readiness; production
hiding stays disabled (Q-25). See the
[e60 record](../MEMORY/records/2026-12-10-e60-codex-round7.md).

Codex round e50 (2026-12-09): continuation under the same owner instruction
(parallel local Codex, max 20 actions each, direct merge to main). Eight
disjoint scopes: R0-05 state.json parser/serializer, Guard named pipe transport
and Guard state machine; R0-07 UI themes; R0-09 tray context menu and waker;
R1-04 item grid model; R1-05 save debouncer and rolling log sink. 481 workspace
tests pass. Not yet wired: tray at runtime, Guard transport into the Guard
process, log sink and debouncer into App. Production hiding stays disabled
(Q-25). See the [e50 record](../MEMORY/records/2026-12-09-e50-codex-round6.md).

Codex round e40 (2026-12-09): the owner answered Q-19..Q-26 on decision cards
(ADR-034) and asked to continue with parallel Codex agents, max 20 actions each.
Seven disjoint scopes: R0-09 App composition wiring and Shell_NotifyIconW tray
wrapper; R0-07 high-contrast capability; R0-05 recovery record v1 validation,
Guard IPC frame codec, rearm consent tokens and a VM-only spike harness with
runbook. 425 workspace tests pass. Production icon hiding stays disabled until
the owner runs the VM spike (Q-25). See the
[e40 record](../MEMORY/records/2026-12-09-e40-codex-round5.md).

Codex round e30 (2026-12-09): the owner accepted the R0-07 and R0-09 draft
specs ("Mulai saja, saya percaya spec nya") and asked to start native work;
the 10-agent instruction again overrides the WIP limit for this round. Nine
disjoint scopes ran: R0-07 drop validation, OLE registration RAII, high-contrast
reader, window-generation guard and Drape chooser; R0-09 lifecycle
coordinator, tray command router, redacted logging/retention and single-instance
mutex. 57 new tests; nothing wired into `main` yet. See the
[e30 record](../MEMORY/records/2026-12-09-e30-codex-round4.md).

Codex round e20 (2026-12-09): owner instruction "lanjutkan implementasi dengan
10 agen codex" overrides the WIP limit of 3 for this round only, and the owner
asked for direct merges to main without PRs. Nine independent file scopes were
found (no tenth without overlap or busywork): R0-05, R0-06 cache, R0-06
enumeration, R0-08 state, R1-01, R1-02, R1-03 regressions and draft R0-07/R0-09
specs. All seven regressions passed on existing code. Specs are drafts pending
architect/QA review. See the [e20 record](../MEMORY/records/2026-12-09-e20-codex-round3.md).

Codex round e10 (2026-12-09), based on main 139c022 after the e00 round was
merged: R1-02 moved to REVIEW (partial) and R0-08 re-entered WIP to keep the
limit at three. Three wrapper-bounded Codex sessions (17/18/14 of 20 tool
actions): R0-05 host-loss suspension coverage, R0-06 owned `IconBitmap`
conversion, R0-08 fix for disabled callbacks reading input. See the
[e10 record](../MEMORY/records/2026-12-09-e10-codex-next-round.md).

Codex round (2026-12-09): three wrapper-bounded Codex sessions (20 tool actions
each) continued the same three WIP tasks from a snapshot of the 2026-11-30
working state: R0-05 replay coverage, R0-06 pure DIB normalization and an R1-02
`missingSince` precision fix. Merged result passes format, Clippy, 310 workspace
tests and 8 boundaries; independent review and native evidence pending. See the
[e00 record](../MEMORY/records/2026-12-09-e00-codex-parallel-continuation.md).

Current parallel round (2026-11-30): `recovery_d1` and `icons_d2` own disjoint
source files; `qa_d3` owns the sole sequential validation queue. All three
acknowledged full assignments, resolving the prior dispatch blocker. Each session
is capped at 20 assistant turns. Root owns shared records/cards and independent
source review. Existing dirty changes and the three-task WIP limit are preserved.
See the [current round record](../MEMORY/records/2026-11-30-d00-parallel-continuation.md).
Both fixes are reviewed and verified: 39 recovery and 14 icon-worker tests,
319 workspace tests, 122 recovery-feature shell tests, 8 architecture boundaries,
locked Release/format/warning-denied Clippy, 95.65% Core line coverage (2792/2919)
and two rejected mutations with exact restoration. Successive sole QA sessions
continued the same queue at their 20-turn ceilings; no completed stage replay.
See [final QA](../MEMORY/records/2026-11-30-d05-final-qa.md). Full native/integration
and Windows evidence remain pending; no commit, merge, push or DONE is implied.

Previous continuation attempt (2026-11-30) was blocked by empty child-agent
assignment payloads across initial and retried dispatches. No source changes
or new verification evidence resulted. The 20-turn session limit was retained;
resume from b00-b04 when dispatch works. See the
[dispatch record](../MEMORY/records/2026-11-30-c00-dispatch-blocker.md).

Current owner-authorized parallel continuation (2026-11-30): `recovery_continue`
and `icons_continue` own disjoint source files; `qa_continue` owns the sole
sequential validation queue. Each session is capped at 20 assistant turns.
Root owns shared records and task cards. The previous a20 QA checkpoint passed
its integrated gates; it is historical evidence, not a rerun for this round.
R1-02 remains WIP with native confinement/publication blockers and no active
source writer. See the [current round record](../MEMORY/records/2026-11-30-b00-parallel-continuation.md).

Current bounded changes are verified: 37 recovery tests, 12 icon-worker tests,
315 workspace tests, 120 recovery-feature shell tests, 8 architecture boundary
tests, locked Release/format/warning-free Clippy, 95.38% Core line coverage
(2723/2855 lines; 93.70% regions) and two rejected behavioral mutations with
exact source restoration. The first QA session handed its existing runner to
a fresh sole verifier at its turn ceiling; no completed stage was replayed.
See [final QA](../MEMORY/records/2026-11-30-b04-final-qa.md). Native integration
and Windows evidence remain pending; no commit, merge, push or DONE is implied.

Owner-authorized 2026-11-30 continuation uses ten agent sessions in waves, each capped at 20 assistant turns, with at most three child agents active and three task IDs WIP. Root owns shared files; authors preserve the dirty baseline; a single designated QA session owns the sequential validation queue. See the [ten-agent execution record](../MEMORY/records/2026-11-30-ten-agent-continuation.md). Current results are pending; historical evidence below is not a rerun.

Owner-authorized next parallel round (2026-11-27): two implementation agents own disjoint source files, and `qa_continue` owns the sole sequential verification queue. Each agent session is capped at 20 assistant turns and must persist its handoff before stopping. Root owns shared records and source review. Existing dirty changes are preserved. See the [next-round record](../MEMORY/records/2026-11-27-parallel-next.md).

This round is verified for its bounded scopes: accepted Safe remains terminal through owner mediation; owned temporary cleanup validates authority/identity, shares namespace admission, retains uncertainty and tombstones confirmed removal. Source review accepts both. Sole QA sessions continued the same queue within their 20-turn ceilings: 44 recovery tests, 42 publication tests, 276 workspace tests, 8 architecture boundaries, locked Release/format/warning-free Clippy, 95.28% Core line coverage (93.58% regions), and two rejected mutations with exact source restoration. The runner is finished. See [final QA](../MEMORY/records/2026-11-27-parallel-next-final-qa.md). Both full tasks remain WIP for native adapters, App/Guard integration and Windows evidence; no commit, merge or DONE is implied.

Resumed owner-authorized 2026-11-27 round is verified for its bounded scopes: terminal Safe cleanup now honors fresh responsible-owner mediation, and BeforeMutation publication requires operation-specific unchanged bindings. Architect source review, both tests-first regressions and both behavioral mutations pass; final sequential QA passes 42 recovery tests, 38 publication tests, 270 workspace tests, 8 architecture boundaries, locked Release/format/warning-free Clippy and 95.06% Core line coverage (93.24% regions). Exact source bytes were restored after mutations. Two implementation sessions and successive sole-QA sessions used the requested 20-turn ceilings. See the [resumed round record](../MEMORY/records/2026-11-27-parallel-resumed.md) and [final QA](../MEMORY/records/2026-11-27-parallel-resumed-final-qa.md). Both full tasks remain WIP pending native adapters, App/Guard integration and Windows evidence. No commit, merge or DONE is implied.

Earlier 2026-11-27 handoff (superseded by the resumed evidence above): the same two WIP tasks proceed in disjoint files with a 20-turn ceiling per agent session and one sequential QA owner. See the [current round record](../MEMORY/records/2026-11-27-parallel-continuation.md). Architect-approved recovery scope requires fresh authority after an uncertain terminal release; publication investigation and current-round evidence are pending. No native mutation, commit, merge or DONE is implied.

Current owner-authorized round: `recovery_finalize` corrected stopped retries so only explicit Restore reacquires; HostLost and ExternalChange retain their specialized paths. `persistence_continue` bound publication admission to the registered exact bytes. Sessions stayed within 20 turns, and one QA session ran the queue sequentially. Final evidence: 5 focused recovery/loss/duplicate tests, 33 focused publication tests, 261 workspace tests, 8 architecture boundaries, 92.67% Core line coverage (88.68% regions; recovery.rs 96.31%), Release build, format, warning-free Clippy and two rejected mutations with exact hash restoration. Root resolved the boundary-runner handoff and checked 143 local links plus scoped whitespace. See the [round record](../MEMORY/records/2026-11-26-parallel-coordinated-publication.md), [final QA evidence](../MEMORY/records/2026-11-26-parallel-coordinated-publication-final-qa.md) and [interrupted-session checkpoint](../MEMORY/records/2026-11-26-parallel-coordinated-publication-qa.md). Both tasks remain WIP: native recovery/filesystem adapters, App/Guard integration and Windows 10/11 evidence are still pending. No native desktop/config operation, commit, merge or DONE is implied.

Latest owner-authorized continuation: `recovery_next` joined the existing coordination and read-budget prototypes; `persistence_next` bound the temporary lifecycle to a bounded root/writer/object registry. Implementation sessions ended at 20 and 19 turns. Sole sequential QA passed 34 recovery tests, 30 publication tests, 254 workspace tests, 8 boundaries, locked Release/format/Clippy and 94.39% Core line coverage; two behavioral mutations were rejected with exact-byte restoration. `qa_next` handed the persisted queue to a fresh `qa_finish` session after reaching 20 turns. Final boundary PATH correction and warning-free nonincremental Clippy are documented in the [QA evidence](../MEMORY/records/2026-11-26-parallel-budget-binding-qa.md). Architect source review accepts these bounded subsets. Only the same two full tasks remain WIP pending native/integration/VM evidence. Existing dirty changes remain preserved; no native mutation, commit, merge or DONE is implied. See the [current checkpoint](../MEMORY/records/2026-11-26-parallel-budget-binding.md).

Current owner-authorized continuation (2026-11-26): completed within the 20-turn ceiling per agent session. `recovery_round` added a pure read-budget prerequisite; `persistence_round` added a shell-local one-shot temporary lifecycle; `qa_round` completed the only sequential queue. Architect/source review and final sequential gates pass: 242 workspace tests, 8 boundary tests and Core line coverage 93.82%; see the [continuation record](../MEMORY/records/2026-11-26-parallel-recovery-temporary.md) and [QA evidence](../MEMORY/records/2026-11-26-parallel-recovery-tokens-qa.md). The same two tasks remain WIP pending native integration and platform evidence; no desktop mutation or native filesystem operation was added. Existing dirty changes remain preserved. Graph tools were unavailable; bounded source reads were used.

The [parallel follow-up](../MEMORY/records/2026-11-26-parallel-follow-up.md) is reviewed for its bounded scopes: duplicate Restore preserves the pending write/settled handoff, and publication/quarantine classification rejects incomplete or contradictory evidence. Architect/QA review found and fixed two quarantine proof gaps with behavioral RED evidence. Final sequential QA passed Release, format, denied-warning Clippy, **220 workspace tests**, **8 boundary tests**, two rejected mutations with exact-byte restoration and **92.28% Core line coverage**; see the [final evidence](../MEMORY/records/2026-11-26-parallel-follow-up-qa.md). Each delegated session stayed within 20 turns. The complete tasks remain WIP because native recovery/filesystem and integration prerequisites are unfinished; no merge or DONE is implied.

The immediately preceding continuation (also limited to 20 turns per agent) completed the experimental coordination kernel and lookup-free UTF-16 path-key provider; see its [QA record](../MEMORY/records/2026-11-26-parallel-continuation-qa.md). The newer scope and evidence above supersede only its ownership/checkpoint, not its code. Native actions remain unimplemented and unauthorized by these pure slices.

The earlier bounded 2026-11-26 continuation implements an experimental R0-05 coordination kernel (12 focused tests passed, no visibility commands) and an R1-02 Windows literal UTF-16 `PathKeys` provider (9 focused tests passed). The stale-authority acquisition finding has a regression test. Release build, format, denied-warning Clippy, workspace tests, 8 boundary tests and two load-bearing mutations passed; Core line coverage is 91.65%. Exact evidence and environment limits are in the [continuation QA record](../MEMORY/records/2026-11-26-parallel-continuation-qa.md). These are partial reviewed slices, not full recovery or filesystem acceptance; no merge or DONE is implied. Continue the complete recovery protocol, native filesystem confinement/publication and application composition only under their existing prerequisites.

R0-02 remains REVIEW; see its [record](../MEMORY/records/2026-11-25-R0-02-rust-workspace.md). R0-03 is integrated on main with hosted Actions pending. R1-01's domain/port/fake and bounded R0-06/R0-08 adapters remain partial REVIEW and do not satisfy full migration/native acceptance. R1-02 gained the Windows `FileSystem` config-store adapter in e90; it still needs a Windows 10 run, helper-process writer exclusion and a legacy-file compatibility run. R0-06 provider/source and worker/UI/native integration, R0-08 native hook integration, R1-03 persistence/native integration and R0-04 full host acceptance remain pending. R0-10 and R1-06 remain BLOCKED on new evidence. No old DONE status satisfies these dependencies.

## Phase state

| Work | Status |
|---|---|
| R0 documentation | REVIEW: R0-01 reviewed baseline, merge pending |
| R0 Rust foundation/spikes | R0-02/R0-03 REVIEW; R0-04 partial REVIEW; R0-05/R0-06/R0-07/R0-08/R0-09 WIP (partial); R0-10 BLOCKED |
| R1 Rust core/UI/parity | R1-01 partial REVIEW; R1-02 partial REVIEW (Windows config-store adapter added e90); R1-03 pure subset REVIEW; R1-04/R1-05 WIP (partial); R1-06 BLOCKED |
| P2–P5 Windows product phases | TODO, wait for Rust foundation/core |
| P6 other platforms | Post-v1, unverified Rust/Slint support |

## Open decisions

The owner answered Q-19 to Q-26 on 2026-12-09 ([ADR-034](../MEMORY/DECISIONS.md)): translucent colour for MVP with blur post-MVP (Q-19); App + Guard <100 MB until R0-09 measurements (Q-20); own Shell_NotifyIconW tray (Q-21, tray part only); Velopack preferred pending P5-03 (Q-22); tabs as pages and read-only folder portals (Q-23); rearm only by explicit command plus confirmation (Q-24); recovery record v1 with read-only legacy records (Q-26). Still open: Q-25 (awaits the owner's VM spike numbers) and the backend/renderer/UIA/drop part of Q-21. On 2026-12-10 the owner chose option A: startup config load may quarantine a corrupt config by rename. See [BACKLOG](./BACKLOG.md). Windows minimum, MIT/Drape name, no default network and opt-in updates remain unchanged.

## Historical completion ledger (C# / earlier documentation only)

The following original entries retain their dates/results and do not count toward Rust completion.

| ID | Title | Date | Record |
|---|---|---|---|
| P1-01 | Core domain model (records, validation, one item per Drape) | 2026-10-23 | [record](../MEMORY/records/2026-10-23-P1-core-domain-config-layout.md) |
| P1-02 | Interface contracts in Core, with a fake for each | 2026-10-23 | [record](../MEMORY/records/2026-10-23-P1-core-domain-config-layout.md) |
| P1-06 | Layout maths (`LayoutService`) in Core | 2026-10-23 | [record](../MEMORY/records/2026-10-23-P1-core-domain-config-layout.md) |
| P1-11 | Debounced persistence with a shutdown flush | 2026-10-23 | [record](../MEMORY/records/2026-10-23-P1-core-domain-config-layout.md) |
| P0-01 | Scaffold repo and Avalonia solution | 2026-10-25 | [record](../MEMORY/records/2026-10-25-phase0-p1-batch.md) |
| P0-02 | CI on GitHub Actions + Dependabot | 2026-10-25 | [record](../MEMORY/records/2026-10-25-phase0-p1-batch.md) |
| P0-08 | App skeleton: composition root, DI, logging, single-instance, tray, `--restore-desktop` | 2026-10-25 | [record](../MEMORY/records/2026-10-25-phase0-p1-batch.md) |
| P1-03 | ConfigStore: atomic save, backup, quarantine, migration | 2026-10-25 | [record](../MEMORY/records/2026-10-25-phase0-p1-batch.md) |
| P1-07 | Create, rename and delete a Drape (Core logic) | 2026-10-25 | [record](../MEMORY/records/2026-10-25-phase0-p1-batch.md) |
| P0-10 | Custom subagent definitions | 2026-10-25 | [record](../MEMORY/records/2026-10-25-p0-10-p1-12-p1-04.md) |
| P1-12 | Phase 1 testing: coverage (Core 85.8%), baseline | 2026-10-25 | [record](../MEMORY/records/2026-10-25-p0-10-p1-12-p1-04.md) |
| SETUP-01 | Project structure: `docs/`, `MEMORY/`, `TASKS/`, `CLAUDE.md`, `AGENTS.md` | 2026-10-09 | [project setup](../MEMORY/records/2026-10-09-project-setup.md) |
| DEC-03 | Windows 10 22H2 minimum (owner); other platforms' minimums and channels (ADR-023) | 2026-10-10 | [record](../MEMORY/records/2026-10-10-windows-10-minimum-and-platform-minimums.md) |
| DEC-02 | Remaining open questions answered with research (ADR-022); root README and LICENSE | 2026-10-10 | [record](../MEMORY/records/2026-10-10-remaining-questions-readme-licence.md) |
| DEC-01 | Owner decisions: MIT, final name Drape, Windows first, mobile scope, `Fence`→`Drape` (ADR-019..021) | 2026-10-10 | [owner decisions](../MEMORY/records/2026-10-10-owner-decisions-licence-name-rename.md) |
| DOCS-01 | Restructure and translate all documentation to English; reference layout adopted | 2026-10-10 | [docs restructure](../MEMORY/records/2026-10-10-docs-restructure-and-translation.md) |

## Updating the board

Claim active card and board together; one owner, WIP <=3. Review by a different role before DONE. Add the record/index/progress update in the same commit. Do not overwrite historical completion evidence to manufacture Rust parity.
