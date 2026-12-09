# Feature Spec — R0-09 Lifecycle, tray and resource baseline

**Written:** 2026-12-09 — **before** implementation  
**Task:** R0-09  
**Author:** architect  
**Status:** Accepted by the owner on 2026-12-09 ("Mulai saja, saya percaya spec nya") without separate architect/QA review; implementation started in round e30  
**Spec refs:** [task card](../../TASKS/RUST-MIGRATION.md), [system architecture](../../docs/ARCHITECTURE/00-SYSTEM-ARCHITECTURE.md), [tech stack](../../docs/ARCHITECTURE/01-TECH-STACK.md), [Rust migration](../../docs/ARCHITECTURE/03-RUST-MIGRATION.md), [build and release](../../docs/DEVOPS/00-BUILD-AND-RELEASE.md), [testing strategy](../../docs/TESTING/00-TESTING-STRATEGY.md), [security and privacy](../../docs/SECURITY/00-SECURITY-AND-PRIVACY.md), [R0-05 recovery coordination](./R0-05-native-icon-recovery.md), [ADR-025 onward](../DECISIONS.md), [backlog](../../TASKS/BACKLOG.md).

## Problem

The Rust scaffold does not yet establish an application lifecycle that coordinates normal startup, single-instance signaling, tray commands, renderer-independent recovery, Guard responsibility, logging and orderly shutdown. R0-09 must make that lifecycle reviewable and measure App + Guard resource costs without implying that a successful compile proves native tray, renderer or recovery behavior.

The current [`drape-app` entry point](../../crates/drape-app/src/main.rs) parses `--restore-desktop` before calling the UI route, but its help text says native recovery is unavailable until R0-05. This is scaffold behavior, not recovery acceptance.

## What `docs/` Already Decides

| Decision | Source |
|---|---|
| Rust + compiled Slint components, Windows 10 22H2 x64 minimum, Windows 11 primary; this is the target design, not proven runtime behavior. | [ADR-025](../DECISIONS.md); [migration](../../docs/ARCHITECTURE/03-RUST-MIGRATION.md) |
| App owns composition, CLI, lifecycle, single-instance coordination and tray command routing; Guard is an independent minimal recovery process. | [system architecture](../../docs/ARCHITECTURE/00-SYSTEM-ARCHITECTURE.md) |
| Parse `--restore-desktop` before renderer/UI startup, coordinate with live ownership, and do not let a second instance restore a live App's icons. | [system architecture](../../docs/ARCHITECTURE/00-SYSTEM-ARCHITECTURE.md); [R0-05](./R0-05-native-icon-recovery.md) |
| Durable ownership intent and authenticated Guard readiness precede any icon hide; failed readiness leaves icons at their pre-transaction visibility. | [CLAUDE.md](../../CLAUDE.md); [system architecture](../../docs/ARCHITECTURE/00-SYSTEM-ARCHITECTURE.md); [R0-05](./R0-05-native-icon-recovery.md) |
| Every exit initiates bounded authorized restoration; unresolved restoration keeps recovery responsibility and reports Pending. Config/log failure cannot block restoration; panic hooks and Drop do not guarantee abort/kill recovery. | [CLAUDE.md](../../CLAUDE.md); [R0-05](./R0-05-native-icon-recovery.md); [ADR-026](../DECISIONS.md) |
| UI component/model/image access is confined to the Slint event loop; workers return owned data through event-loop invocation or a verified equivalent, with weak UI references. | [system architecture](../../docs/ARCHITECTURE/00-SYSTEM-ARCHITECTURE.md) |
| Core and shared UI remain platform-free; native APIs and reviewed unsafe belong in the matching shell adapter. Capability data gates supported actions. | [system architecture](../../docs/ARCHITECTURE/00-SYSTEM-ARCHITECTURE.md); [migration](../../docs/ARCHITECTURE/03-RUST-MIGRATION.md); [ADR-028](../DECISIONS.md) |
| Logs are local and redacted, paths only at Debug, with a rolling writer and explicit flush lifetime; log failure cannot prevent recovery. | [system architecture](../../docs/ARCHITECTURE/00-SYSTEM-ARCHITECTURE.md); [security](../../docs/SECURITY/00-SECURITY-AND-PRIVACY.md) |
| Existing ceilings are idle CPU <0.5% average, combined App + Guard working set <100 MB after 30 minutes at 20 Drapes × 20 items, and startup median <1.5 s on SSD. Measure additional private bytes, GPU memory, per-panel growth and binary/package sizes. | [ADR-025](../DECISIONS.md); [migration](../../docs/ARCHITECTURE/03-RUST-MIGRATION.md); [testing](../../docs/TESTING/00-TESTING-STRATEGY.md) |
| No network or telemetry by default; the App stays non-elevated. Membership changes do not move, rename or delete user files. | [security](../../docs/SECURITY/00-SECURITY-AND-PRIVACY.md); [CLAUDE.md](../../CLAUDE.md) |
| Owner answers 2026-12-09 (ADR-034): Q-19 MVP translucent without blur; Q-20 keep App + Guard <100 MB until R0-09 measurements; Q-21 tray uses an own `Shell_NotifyIconW` wrapper (backend/renderer/UIA/drop still open); Q-22 Velopack evaluated in P5-03. | [backlog](../../TASKS/BACKLOG.md); [ADR-025](../DECISIONS.md) |

## Scope and non-goals

R0-09 specifies the Rust App lifecycle and command routing, single-instance signaling, tray-to-App event delivery, redacted rolling-log lifetime, recovery-mode startup, Guard lifecycle coordination, shutdown behavior, and a reproducible App + Guard resource baseline. It must consume the accepted R0-05 contracts; it does not replace or weaken them.

This task does not select a tray crate, final Slint backend/renderer, native host/handle strategy, blur MVP priority, package/updater implementation, or a new numeric resource budget. It does not add product features, change config/recovery schemas, add a general async runtime, enable icon hiding, or claim that Slint controls are OS-native. No platform beyond the Windows v1 target is in scope. Q-19 through Q-22 remain owner/architect decisions as appropriate.

## Layering and interfaces

| Crate | R0-09 responsibility and boundary |
|---|---|
| `drape-core` | Reuse reviewed, pure recovery/lifecycle contracts from R0-05. No Slint, Win32, filesystem, process, environment, network, wall-clock access or unsafe code. This spec adds no Core interface. |
| `drape-infrastructure` | Own the selected rolling-log writer/retention adapter and its redaction boundary. It performs no desktop recovery and does not import Shell. Initialization and flush are controlled by App. |
| `drape-shell-windows` | Own reviewed Windows single-instance signaling, tray/native event source, Guard transport and native resource wrappers. Shell reports typed outcomes; it does not call UI components or make Core decisions. Any unsafe block requires a SAFETY comment and reviewed lifetime/RAII contract. The actual tray API and native integration are unverified pending Q-21 evidence. |
| `drape-ui` | Own Slint components and presentation only. UI work is event-loop confined and OS-neutral; it does not import Shell or test OS identity. No tray/native handle is stored in a view model. |
| `drape-app` | Compose adapters, parse CLI before UI/renderer creation, own lifecycle and command routing, signal an existing live owner, and serialize startup/shutdown/recovery requests. It maps opaque window IDs if a native bridge is required; native handles do not enter Core/UI data. |
| `drape-guard` | Remain an independent minimal recovery executable without Slint, renderer, general App runtime, config dependency or log dependency. It receives only bounded authenticated recovery messages and remains responsible until restoration is verified and cleanup succeeds. |
| `drape-test-support` / tests | Supply deterministic fake coordination, tray, Guard, logging, clock and recovery effects as needed. Test data is synthetic/in-memory; no real user config, personal path, desktop-icon mutation, Explorer termination or registry/system change. |

No final backend, renderer or tray dependency is selected here. The R0-02 baseline pin and its configured features may be recorded as the measured candidate, not called the final Q-21 answer. Any interface spanning crates needs owner review by the responsible roles before two-sided implementation.

## Behavior and lifecycle contract

1. Parse CLI arguments before renderer initialization. `--restore-desktop` enters the standalone recovery route without loading Slint/UI, but it must still acquire the shared user/session ownership coordination and request a live owner's restoration when that owner is validated. It never acts from a blind toggle or stale record. These requirements follow [system architecture](../../docs/ARCHITECTURE/00-SYSTEM-ARCHITECTURE.md) and [R0-05](./R0-05-native-icon-recovery.md); current implementation is incomplete.
2. Normal startup acquires or signals single-instance ownership before recovery-record inspection. A duplicate signals the validated owner and exits; it cannot independently restore or start a second tray/UI session. Uncertain identity or coordination fails closed without icon mutation.
3. Initialize lifecycle services with bounded queues and explicit cancellation/shutdown ownership. Tray events become typed App commands and are delivered to the App/Slint event loop through the eventual verified integration. A late or duplicate command after shutdown or generation replacement is ignored. Tray callbacks do not perform recovery, filesystem I/O, logging with unbounded work, or UI mutation off the event loop.
4. App and Guard use the R0-05 authenticated, bounded, generation-scoped protocol. Before any later feature is authorized to hide icons, durable ownership intent and matching Guard readiness must precede mutation, and readiness/health is revalidated at the mutation boundary. This R0-09 task itself performs no real hide/show operation.
5. Shutdown closes command admission and stops workers/hooks/watchers as applicable, then requests bounded authorized restoration and verifies completion before disarming Guard. Config and log flushes cannot block or precede required restoration. If recovery is incomplete, preserve durable evidence and Guard responsibility, return/report Pending, and do not report clean completion.
6. Normal exit, typed errors and best-effort panic handling enter the restoration path. Abort, forced kill, both-process loss and reboot are not covered by in-process callbacks; they rely on Guard and coordinated next-start/standalone restore as specified by [R0-05](./R0-05-native-icon-recovery.md). No unwind may cross FFI.
7. Log records contain no input history, file contents, user paths or names at normal diagnostic levels. Redaction is tested before the rolling sink; retention follows the documented 14-day local policy. Logging failure is observable but never changes recovery outcomes.

## Data and configuration

No application or recovery schema change is part of R0-09. Keep log data local and bounded by the existing retention policy. Recovery IPC and log queues have explicit limits before allocation; do not put raw tray/input events, file paths, handles, or arbitrary process/path requests into durable state or logs. Preserve schema-1 config compatibility and unknown values; a language migration alone does not justify a version bump ([migration](../../docs/ARCHITECTURE/03-RUST-MIGRATION.md)).

## Platform matrix and measurement plan

This task produces a baseline, not a promise that the target meets its ceilings. Use pinned Release artifacts and record commit, toolchain, target, lockfile, enabled features, backend/renderer, Windows edition/build, hardware, power mode, DPI, monitor count, item/panel dataset, cache warmth, blur/effect setting and measurement-tool version. Resource experiments use a checkpointed disposable test VM/account and synthetic fixture data; no personal configuration or production desktop state.

| Run | Method and recorded outputs | Existing comparison |
|---|---|---|
| `idle_no_redraw_10m` | After startup settles with 20 synthetic Drapes × 20 synthetic items, observe App + Guard for 10 minutes. Capture machine-normalized and one-logical-processor CPU, process working sets, private bytes, GPU memory, redraw/frame activity and per-process handles. Include a trace or equivalent showing idle rendering behavior. | Machine-normalized App + Guard average CPU <0.5%; no continuous idle redraw. |
| `retention_30m_20x20` | Hold the same synthetic workload for at least 30 minutes. Record baseline, peak, final, sampling interval, decimal MB/MiB units and trend for each process; report summed working set separately from private bytes and note shared-page double counting. | Combined App + Guard working set <100 decimal MB; no steady growth. |
| `startup_cold_n10` / `startup_warm_n10` | Ten samples each, process start to configured Drapes visible and interactive, candidate host attached, and required Guard ready. Define cache state and report every sample plus median; record degraded/error startup separately. | Median <1.5 s for each declared profile on SSD. |
| `binary_and_portable_size` | Record App and Guard executable sizes separately, combined raw size, portable ZIP compressed download size, extracted installed size and runtime prerequisites. Include reproducible artifact hashes/metadata. Installer/updater-specific size and behavior are not inferred from the ZIP. | Report values without creating a tighter numeric ceiling; Q-20 remains open. |
| `backend_renderer_eventloop_observation` | Record the exact configured candidate and whether tray notifications/commands reach the intended event loop, shutdown unregisters the source, UI stays responsive and no redraw continues at idle. Repeat only eligible candidates already available without changing dependency manifests. Record unsupported/failed operations. | Evidence input for Q-21/R0-10; no final selection in R0-09. |

Run the declared profiles on Windows 10 22H2 x64 and the selected supported Windows 11 build. For interactive UI/tray observations, record exact build, DPI and monitor count; include 100%, a non-100% DPI, and mixed-scale two-monitor coverage where the VM supports it. These runs do not prove all promised one-to-four monitor, accessibility, host, drag/drop or UIA behavior; see [testing strategy](../../docs/TESTING/00-TESTING-STRATEGY.md). If a condition is unavailable, mark it uncovered rather than infer success.

Record blur/effect setting for every run. If both existing profiles are measurable, report separate results and fallback behavior; do not use those measurements to decide Q-19. Q-20 evidence is the raw resource and size dataset plus variance and reproducibility metadata, from which an owner can set tighter limits later. Q-21 evidence includes configured candidate identity, event-loop/tray observations, failures and platform matrix, leaving final choice to R0-10. Q-22 evidence includes the App/Guard artifacts, ZIP, install footprint and prerequisites; package/update/rollback/uninstall selection stays with P5-03 and the owner.

## Desktop safety and abuse cases

- A failed/forged Guard readiness, stale generation, corrupt state, denied IPC/lock or uncertain owner must not authorize icon mutation. Preserve pre-transaction visibility and present/record a typed failure; no blind toggle.
- A second App or standalone restore racing a live owner must signal/request owner-mediated restore and exit or return Pending. Timeout never authorizes takeover or termination of the owner.
- Guard loss while App lives suspends further icon changes and requests bounded restoration of established owned changes. Failure retains recovery evidence and responsibility; rearming requires the R0-05 contract.
- Config/log write failure, full queue, event-loop rejection, shutdown timeout or panic must not skip restoration or free live native resources. Abort/forced kill cannot be claimed to invoke Rust cleanup.
- Tray events delivered after shutdown, from an old generation, or more than once cannot repeat restore, re-enable hiding, or touch disposed UI. Unknown commands fail closed.
- Crafted or oversized IPC/log/tray payloads cannot trigger unbounded allocation, arbitrary process control, path execution or sensitive logging. No network, elevation, registry mutation, Explorer termination or user-file mutation is introduced.
- All automated tests use fake effects and synthetic in-memory state. Native recovery/hide/show and Explorer restart are outside this spec's automated acceptance; Explorer restart remains manual in a checkpointed VM under [security](../../docs/SECURITY/00-SECURITY-AND-PRIVACY.md).

## UI

The existing top-level Settings/About attribution requirement remains ([tech stack](../../docs/ARCHITECTURE/01-TECH-STACK.md)); this task does not decide new screens or menu inventory. Tray commands must have typed, accessible outcomes through the established App/UI boundary. Verify keyboard access, high contrast and UIA only where the selected pinned Slint support and interactive Windows harness can demonstrate it. Support in the current backend is unverified; report unsupported cases for Q-21 rather than claiming success.

## Tests and acceptance evidence

These are required future cases, not tests run by this documentation task. Add tests before implementation and run targeted tests through the designated QA queue.

| Layer | Named cases |
|---|---|
| App/lifecycle unit with fake effects | `restore_cli_routes_before_renderer_initialization`; `unsupported_cli_args_fail_closed`; `duplicate_app_signals_owner_without_recovery`; `restore_request_suspends_rehide_before_completion`; `shutdown_orders_restore_before_config_and_log_flush`; `config_flush_failure_does_not_block_restore`; `log_flush_failure_does_not_block_restore`; `recovery_pending_retains_guard_responsibility`; `panic_path_is_best_effort_and_never_unwinds_across_ffi` |
| Tray/event-loop adapter | `tray_command_is_delivered_once_on_app_event_loop`; `tray_shutdown_unregisters_before_event_loop_exit`; `stale_tray_generation_is_ignored`; `event_loop_rejection_does_not_mutate_recovery_state`; `unknown_tray_command_fails_closed` |
| Logging/security | `redacted_log_event_excludes_paths_names_and_input`; `rolling_log_retention_is_bounded_to_policy`; `log_queue_full_does_not_block_recovery`; `oversized_ipc_and_log_fields_are_rejected_before_allocation` |
| Guard/recovery adapter with synthetic state | `guard_readiness_failure_never_authorizes_hide`; `guard_loss_suspends_mutation_and_requests_restore`; `live_owner_restore_is_mediated`; `stale_generation_and_spoofed_peer_are_rejected`; `abort_and_forced_kill_require_independent_recovery` |
| Architecture and mutation checks | `app_composes_only_approved_adapters`; `core_ui_have_no_native_or_io_boundary`; `guard_dependency_closure_excludes_slint_and_renderer`; `restore_cli_path_does_not_initialize_ui`; mutations that bypass restore ordering, redact late, accept stale generations, or skip Guard checks must fail the corresponding named test. |
| Windows measurement/manual evidence | `idle_no_redraw_10m`; `retention_30m_20x20`; `startup_cold_n10`; `startup_warm_n10`; `binary_and_portable_size`; `backend_renderer_eventloop_observation`. Attach raw samples, trace/screenshots where relevant, exact environment and limitations. |

Acceptance requires the lifecycle/restore ordering tests, dependency-boundary checks, and complete resource dataset with named cases and limits reported. A passing fake proves the consumer contract, not the tray API, real renderer integration, Windows host behavior, or native recovery. No icon visibility change is required or permitted for this task's test runs.

## What Was Not Determined

Slint's actual tray/backend event delivery, renderer resource profile, host/native-handle compatibility, UIA/accessibility coverage, and shutdown behavior remain unverified until the pinned build is exercised on the Windows matrix. This specification records target contracts and planned evidence, not implementation or native test results. The numeric performance ceilings are existing comparison points, not evidence of achievement.

## Open Questions

| Question | Default assumption | Evidence R0-09 provides; what remains open |
|---|---|---|
| Q-19 — Is blur required in MVP? | Keep blur capability and fallback planned; no scope removal. | Record effect setting and, where both existing profiles are available, resource/visual observations. This does not choose MVP priority. |
| Q-20 — What tighter RAM target and numeric installed/download-size ceiling? | Retain current <100 MB working-set ceiling and report complete measurements. | Raw idle/retention/startup, per-process and package-size data with reproducibility metadata; owner sets any tighter budgets. |
| Q-21 — Which backend/renderer/native-handle, drop and UIA integration? | Use only the current measured scaffold candidate; keep icons visible if safe hosting is not established. | Configured backend/renderer, event-loop/tray observations and failures on named Windows builds. Host, handle, drop and UIA evidence still requires R0-04/R0-07/R0-10; no final choice here. |
| Q-22 — Can Velopack package/update the Rust App + Guard? | Preserve chosen release channels and evaluate existing preference; do not switch it here. | App/Guard binary and portable ZIP/installed footprint plus prerequisites. Rust installer/updater integration, rollback, signing and uninstall recovery remain for P5-03/owner review. |

