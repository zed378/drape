# Feature Spec — R0-07 Slint renderer, accessibility and drop feasibility

**Written:** 2026-12-09 — before implementation  
**Task:** R0-07  
**Author:** architect  
**Status:** Accepted by the owner on 2026-12-09 ("Mulai saja, saya percaya spec nya") without separate architect/QA review; implementation started in round e30  
**Spec refs:** [R0-07 task card](../../TASKS/RUST-MIGRATION.md), [system architecture](../../docs/ARCHITECTURE/00-SYSTEM-ARCHITECTURE.md), [tech stack](../../docs/ARCHITECTURE/01-TECH-STACK.md), [Rust migration](../../docs/ARCHITECTURE/03-RUST-MIGRATION.md), [Windows integration §§6, 9](../../docs/PLATFORM/00-WINDOWS-INTEGRATION.md), [UI/UX](../../docs/UI-UX/00-UI-UX-SPEC.md), [testing strategy](../../docs/TESTING/00-TESTING-STRATEGY.md), [R0-04 borrowed-handle spec](./R0-04-slint-desktop-host.md), [decisions](../DECISIONS.md), [backlog](../../TASKS/BACKLOG.md).

## Problem

The Rust target requires one Slint window per Drape, transparent presentation, accessibility, keyboard access, and native drag/drop. The repository requires evidence for these behaviors with the selected host/backend/renderer; native compilation alone is not evidence of Windows controls, UIA, or successful handle integration ([system architecture, Native window boundary](../../docs/ARCHITECTURE/00-SYSTEM-ARCHITECTURE.md); [UI/UX, Slint implementation constraints](../../docs/UI-UX/00-UI-UX-SPEC.md)).

R0-07 must determine which candidate configurations can be measured and exercised safely, document unsupported public APIs and explicit adapters, and return reproducible compatibility/resource evidence. No Slint renderer, native hosting strategy, accessibility mapping, drop adapter, or blur MVP priority is established by this draft. Windows/Slint behavior remains unverified until tested on the named interactive matrix.

## What `docs/` Already Decides

| Decision | Source |
|---|---|
| Rust + Slint is the target; no WebView, browser engine, JavaScript UI runtime, or .NET runtime in the shipped Rust app. RAM, performance, memory safety, and size are measured goals, not achieved results. | [ADR-025](../DECISIONS.md); [tech stack](../../docs/ARCHITECTURE/01-TECH-STACK.md); [migration](../../docs/ARCHITECTURE/03-RUST-MIGRATION.md) |
| Use compiled `.slint` components and Rust adapters. UI/component/model/image work stays on the Slint event loop; workers return owned data and weak references avoid retaining closed windows. Hand-written Core/shared UI remain safe-only; generated glue is narrowly isolated under ADR-028. | [system architecture](../../docs/ARCHITECTURE/00-SYSTEM-ARCHITECTURE.md); [UI/UX](../../docs/UI-UX/00-UI-UX-SPEC.md); [ADR-028](../DECISIONS.md) |
| One window per Drape. UI owns the window; App bridges it to Shell with an opaque ID; Shell borrows the native handle only for a defined registration lifetime and detaches before destruction. R0-04/R0-07 must establish actual API, threading and renderer requirements. | [system architecture](../../docs/ARCHITECTURE/00-SYSTEM-ARCHITECTURE.md); [R0-04 spec](./R0-04-slint-desktop-host.md) |
| Do not infer supported UIA, host behavior, transparency, focus, or drop behavior from native compilation, a headless test, a plain Win32 window, or legacy Avalonia behavior. | [tech stack](../../docs/ARCHITECTURE/01-TECH-STACK.md); [migration](../../docs/ARCHITECTURE/03-RUST-MIGRATION.md); [UI/UX](../../docs/UI-UX/00-UI-UX-SPEC.md); [R0-04 spec](./R0-04-slint-desktop-host.md) |
| Compare eligible native non-Qt candidates; avoid enabling unused renderer/backend stacks. Report 0/1/5/20-window profiles, CPU/GPU and memory metrics, binary/distribution sizes, and the full build/environment configuration. Existing ceilings remain <0.5% average idle CPU and <100 MB App + Guard working set at 20 Drapes × 20 items; these are not results or tighter Q-20 limits. | [tech stack](../../docs/ARCHITECTURE/01-TECH-STACK.md); [migration performance acceptance](../../docs/ARCHITECTURE/03-RUST-MIGRATION.md); [testing strategy](../../docs/TESTING/00-TESTING-STRATEGY.md) |
| Blur remains planned with solid/translucent fallback; Q-19 (owner, 2026-12-09, ADR-034) puts blur after the MVP, which ships translucent colour. Q-20 keeps <100 MB until measured; Q-21 backend/renderer/UIA/drop integration stays open (tray decided); Q-22 is evaluated in P5-03. | [migration](../../docs/ARCHITECTURE/03-RUST-MIGRATION.md); [backlog](../../TASKS/BACKLOG.md); [ADR-025](../DECISIONS.md) |
| For transparency, test an undecorated Slint window with the candidate backend/renderer and the host selected by R0-04. Blur candidates and fallbacks are documented in the Windows integration spec; the actual Slint/backend facility and Windows results are unverified. | [Windows integration §9](../../docs/PLATFORM/00-WINDOWS-INTEGRATION.md); [R0-04 spec](./R0-04-slint-desktop-host.md) |
| Incoming OLE data includes `CF_HDROP` and `CFSTR_SHELLIDLIST`; outgoing drag offers `CF_HDROP`. A shell-owned `IDropTarget` adapter is used where needed and tied to the borrowed HWND lifetime. Bound/validate payloads, handle COM on its owning STA with message pumping, negotiate effects explicitly, and never make membership changes move/delete files. | [Windows integration §6](../../docs/PLATFORM/00-WINDOWS-INTEGRATION.md); [system architecture](../../docs/ARCHITECTURE/00-SYSTEM-ARCHITECTURE.md) |
| Every control requires a supported accessible role/name/state/action verified through Windows UIA; keyboard-only entry through tray/settings must focus any Drape without the optional global hotkey. Cover high contrast, text scaling, focus, Narrator, and 100–300% DPI with one to four monitors. | [UI/UX](../../docs/UI-UX/00-UI-UX-SPEC.md); [R0-07 task card](../../TASKS/RUST-MIGRATION.md); [testing strategy](../../docs/TESTING/00-TESTING-STRATEGY.md) |
| Renderer readback and coordinate conversion must be verified under native parenting, not inferred from an ordinary top-level window. | [R0-07 task card](../../TASKS/RUST-MIGRATION.md) |

The baseline Slint version and current software/winit diagnostic configuration are not a final Q-21 backend/renderer decision ([ADR-027](../DECISIONS.md); [R0-04 spec](./R0-04-slint-desktop-host.md)). R0-04 host strategy and full matrix remain pending there; if no reviewed host is available, R0-07 must mark host-dependent evidence blocked or not run rather than infer success from an ordinary top-level window.

## Scope and non-goals

R0-07's implementation work is a feasibility spike and evidence package, not product integration:

- Inventory the exact pinned dependency graph and supported candidate backend/renderer configurations. Compare only reproducible candidates with exact toolchain, lock, features, executable and build recorded. A candidate unavailable in that graph is reported unsupported/not evaluated; do not silently enable all features or add a production renderer stack.
- Compare 0, 1, 5 and 20 windows on equivalent workloads. Record CPU, GPU memory, working set, private bytes, per-window growth, and App/Guard executable and distribution artifact sizes. Keep this evidence separate from the full 20 × 20 item application baseline and do not choose Q-20 thresholds.
- Exercise per-pixel transparency on the reviewed R0-04 host when available. Assess documented blur paths and the solid/translucent fallback on Windows 10/11, without deciding Q-19 or claiming an undocumented Windows API is supported by Slint.
- Verify actual Slint controls through Windows UIA/Narrator, keyboard-only entry/focus, high contrast and text scaling with the tested host/backend/renderer. Use pinned headless support only for deterministic presentation checks; it does not replace interactive evidence.
- Validate inbound and outbound native OLE data paths with disposable synthetic test items and record any explicit adapter needed, its HWND/COM lifetime, supported formats, effects and limitations.
- Preserve one-window-per-Drape ownership and borrowed-HWND rules. Record APIs not available through supported public interfaces; do not create equivalents by assumption from Avalonia.

Not in scope: changing the application product scope; choosing or shipping a final backend/renderer or host strategy; production `DesktopHost`, `BlurEffect`, `IDropTarget`, or UIA implementation; changing Core interfaces, config/schema, Cargo manifests or lockfiles; selecting Q-19/Q-20/Q-21/Q-22; icon visibility changes; packaging/updater integration; non-Windows platforms; source retirement; or accepting a feature capability for production. A blocker caused by R0-04 host evidence is reported, not bypassed.

## Layering and interfaces

No Core interface changes are proposed. The spike does not add a capability or product port. Existing neutral port contracts and capability gates remain authoritative ([system architecture](../../docs/ARCHITECTURE/00-SYSTEM-ARCHITECTURE.md); [migration](../../docs/ARCHITECTURE/03-RUST-MIGRATION.md)).

| Crate / area | R0-07 responsibility and boundary |
|---|---|
| `drape-core` | No changes. Remains free of Slint, Windows/OS APIs, direct I/O, unsafe, handles and UI image types. No renderer/accessibility/drop policy enters domain models. |
| `drape-ui` | Own compiled Slint test/presentation components and Rust adapters. UI code uses properties/models/callbacks and event-loop updates only; no native APIs, OS checks, HWND ownership or unsafe in hand-written code. Test focus, accessible metadata, high-contrast fallback and control behavior with actual pinned runtime. ADR-028 generated-code exception stays isolated. |
| `drape-app` | Compose the spike, select a tested configuration, and bridge UI-owned window lifetime to Shell only through the approved opaque ID/private adapter. Cancel stale UI updates by generation. Do not retain/destroy borrowed HWNDs or put them in domain data. |
| `drape-shell-windows` | Own any experiment-only Win32/COM/UIA/native OLE/visual-effect adapter. Use documented, reviewed public APIs where available, narrow unsafe with SAFETY comments, RAII and matching release calls. Register/revoke OLE against the live borrowed HWND; respect owning STA/message pump. Unsupported or unavailable APIs return a reported failure, never an invented toolkit equivalent. |
| `drape-infrastructure` | No changes or renderer/platform dependency. It is not the location for Win32, OLE, UIA or direct renderer calls. |
| `drape-guard` | No Slint or renderer dependency and no changes. It remains an independent minimal recovery process. |
| `drape-test-support` / `tests` / `spikes` | Provide deterministic fakes or isolated experiment harnesses as appropriate. Fakes prove only the adapter client contract; only the named interactive Windows runs prove host/backend behavior. Keep any experiment configuration isolated and record its exact graph. |

Any future raw-handle registration, COM, UIA or effect seam needs explicit thread/apartment, borrowed lifetime, cancellation, error and shutdown contracts before two-sided implementation ([system architecture, Port and cancellation contracts](../../docs/ARCHITECTURE/00-SYSTEM-ARCHITECTURE.md)).

## Data, behavior and platform matrix

No persistent input, user data, configuration or schema is added. Drop samples use generated, disposable test items. Incoming drop changes only Drape membership/reference state; verify source files remain present. An outgoing drag is a test payload only; record the negotiated effect and verify the source is unchanged. Any product behavior that might physically move/delete a file is outside this spike and needs explicit authorization/product contract ([Windows integration §6](../../docs/PLATFORM/00-WINDOWS-INTEGRATION.md); [UI/UX](../../docs/UI-UX/00-UI-UX-SPEC.md)).

| Target | Required configurations |
|---|---|
| Windows | Windows 10 22H2 x64 minimum; selected supported Windows 11 builds (23H2 and 24H2+ rows as applicable); record exact edition/build and GPU/driver. |
| Display | 100%, 125%, 150%, 200%, 300%; one, two and four monitors; mixed DPI, negative virtual-screen origins and monitor reconfiguration. |
| Presentation | Light, dark and high contrast; OS text scaling; record the profile and test account. |

Use preconfigured dedicated VM/test-account profiles and available test hardware; do not change registry or system settings as part of this spike. If a required configuration or transition cannot be exercised under that constraint, record it as not tested. Follow support and coverage caveats in the [testing matrix](../../docs/TESTING/00-TESTING-STRATEGY.md). No test may restart Explorer automatically; any R0-04 restart scenario is manual in a checkpointed VM.

## Measurement and test plan

QA owns validation execution and independently reviews results. Tests/cases below are planned names; they are not claims of existing tests or completed evidence.

| Named case | Method and evidence required |
|---|---|
| `R07-renderer-resource-profile-0-1-5-20` | Release build; same machine/content/effect and cache state for each eligible candidate; 0/1/5/20 windows. Capture repeatable CPU/GPU/private bytes/working set, per-window delta, idle/redraw behavior and executable/distribution sizes. Report samples and measurement tools; distinguish an isolated window spike from the application plus Guard acceptance profile. |
| `R07-transparent-window-on-reviewed-host` | Interactive Win10/Win11 run with actual Slint and the R0-04 reviewed host. Verify transparent surface and host integration, then record artifacts, regressions and recovery of window registration through hide/show/recreate. If no reviewed host exists, record blocked/not run. |
| `R07-blur-and-solid-fallback-matrix` | Record candidate facility/API, support status, visual result and CPU/GPU cost on Win10/Win11. Verify solid/translucent fallback and high-contrast treatment. Do not infer a public Slint blur API or make an MVP recommendation. |
| `R07-uia-narrator-control-contract` | Interactive Windows UIA inspect every actionable control for role, name, state, action, enabled/disabled reason, focus and selection; exercise Narrator. Record controls that cannot be inspected and toolkit/version. |
| `R07-keyboard-tray-settings-drape-focus` | Without mouse or optional hotkey, enter via tray and Settings, choose/focus each Drape, use visible focus, and exercise create, rename, move/resize, ordering, menus and restore entry points. Do not assume Tab traverses separate windows. |
| `R07-high-contrast-text-scaling-dpi` | Toggle light/dark/high-contrast while running; check contrast/backing behavior, text size and focus visibility at listed text/DPI settings; verify mixed-scale coordinate/readback behavior using the reviewed native parent. Record unsupported cases. |
| `R07-renderer-readback-coordinate-conversion` | On the reviewed native parent, compare renderer readback and coordinate conversions with the expected client/physical-pixel bounds across the display matrix. Record exact method and error; do not infer results from an ordinary top-level window. |
| `R07-ole-inbound-formats-reference-only` | Drop generated ordinary test files and supported shell-ID-list samples. Record format, validation/bounds, effect, UI response and membership; reject unsupported virtual/malformed/oversize payloads; verify the source remains unchanged. Include elevated-source refusal behavior without elevation or system changes. |
| `R07-ole-outbound-cf-hdrop` | Drag generated test references to a controlled harmless receiver. Verify `CF_HDROP`, explicit negotiated effect, source remains unchanged, and no file move/delete occurs. Record behavior when receiver/effect is unsupported. |
| `R07-window-recreate-and-stale-completion` | Close/recreate a Drape during pending UI/drop/effect work. Verify old borrowed registration is detached before UI destruction, COM registration revoked, and stale completion cannot update the new window. Do not free live native resources on timeout. |

Deterministic tests should cover capability-off paths, unavailable adapter/public API, invalid/oversize drop payload validation, unsupported formats and stale generation rejection using synthetic in-memory data only. Name each test before implementation and assert the expected fail-closed outcome. The UI headless test cannot be counted as Windows UIA, OLE, actual HWND ownership, transparency or renderer evidence ([testing strategy](../../docs/TESTING/00-TESTING-STRATEGY.md)). Any native/interactive case requires exact OS build, DPI, monitor topology and a named case result; attach raw measurements and limitations.

## Desktop safety and abuse cases

This spike must never hide/show real desktop icons, mutate Guard/recovery state, invoke `--restore-desktop`, restart/kill Explorer, change registry/system settings, elevate, access real user configuration, or read/write user files or personal paths. It must not interfere with the user's live desktop; use a dedicated interactive VM/test account for native evidence. Tests use synthetic in-memory data; interactive OLE uses generated disposable scratch items only. Windows integration docs require no Explorer automation and safe host failure leaves native icons visible ([CLAUDE.md](../../CLAUDE.md); [Windows integration](../../docs/PLATFORM/00-WINDOWS-INTEGRATION.md); [system architecture](../../docs/ARCHITECTURE/00-SYSTEM-ARCHITECTURE.md)).

| Abuse or failure | Required outcome / test evidence |
|---|---|
| Stale, foreign, destroyed or recreated HWND; registration after UI destruction | Reject/stop work; detach/revoke before destruction; never destroy UI-owned HWND. No guessed parent or fallback. |
| Unsupported renderer API or feature-graph drift | Report exact unsupported API/configuration; do not silently enable unused backends, add production dependencies or claim parity. |
| COM registration, target, STA or message-pump failure | Return a bounded failure; keep UI responsive; unregister only owned registration; no leaked COM/native resources. |
| Malformed, virtual, oversize, duplicate or elevated-source drop | Bound and validate before allocating/dispatching; reject unsupported inputs with an accessible explanation; do not elevate or change files. |
| Drop effect requests physical move/delete | Refuse or constrain the test to a harmless receiver; no source mutation. Membership edits remain references only. |
| UIA/Narrator cannot see controls or focus is lost | Record as a failed requirement/compatibility gap; do not claim accessible because the window renders. Preserve keyboard route through tray/settings. |
| High contrast/text scaling or unknown wallpaper reduces contrast | Use documented solid/backing fallback and record unsupported behavior; do not leave required text/focus unreadable. |
| Renderer idle redraw or 20-window resource spike | Record sustained and peak cost and per-window growth; do not extrapolate a smaller profile or claim Q-20 acceptance. |
| Timeout/cancellation while native work still owns resources | Mark result uncertain; keep native owners alive until work stops; reject stale completion by generation. |
| Host discovery or transparency check fails | Stop the host-dependent case; keep native icons visible; do not try a blind Progman or top-level substitution. |

## What Was Not Determined / Open Questions

This draft does not establish which renderer/backend or native-handle, UIA, OLE integration passes, whether Windows blur APIs work with Slint, whether per-pixel transparency survives the reviewed host, or whether the full matrix meets resource goals. Only interactive evidence can settle those claims; missing hardware or host prerequisites remain explicit gaps.

| Question | R0-07 evidence to return; decision remains with owner / later task | Default and backlog |
|---|---|---|
| Q-19 — blur MVP priority | Comparative blur/fallback compatibility and CPU/GPU results on Win10/Win11, plus high-contrast and failure behavior. No scope recommendation or removal. | Answered 2026-12-09 (ADR-034): MVP translucent, blur post-MVP; the comparison remains input for the post-MVP blur setting; [Q-19](../../TASKS/BACKLOG.md) |
| Q-20 — tighter RAM and installed/download-size budgets | Per-candidate 0/1/5/20 measurements, full recorded build/features, artifacts and method. These are input evidence only; R0-09 is the budget-setting measurement task. | Retain current ceilings; do not invent a numeric size ceiling; [Q-20](../../TASKS/BACKLOG.md) |
| Q-21 — backend/renderer/native integration | Capability/API inventory and actual host/transparency/UIA/OLE/DPI results, limitations and unsupported public APIs across the required matrix. Architect/R0-10 records the selection. | Minimal eligible native deployment; keep icons visible if safe hosting cannot be established; [Q-21](../../TASKS/BACKLOG.md) |
| Q-22 — Rust packaging/updater | R0-07 may attach raw executable/artifact sizes, but it does not test installer, update, rollback, uninstall or choose a package. P5-03 and release engineering own that evaluation. | Existing channels retained pending Rust validation; [Q-22](../../TASKS/BACKLOG.md) |

No other unresolved product decision is silently resolved here. A mismatch or undocumented requirement discovered during the spike goes to [TASKS/BACKLOG.md](../../TASKS/BACKLOG.md); architecture changes require the deviation/ADR process. Implementation started 2026-12-09 after owner acceptance; see the e30 round record.
