# R0-09 typed tray command router

Date: 2026-12-09
Role: ui-engineer (App lifecycle)
Scope: `crates/drape-app/src/tray_commands.rs`; pure App-side routing only.

## Checkpoint

Read CLAUDE.md, the R0-09 card, accepted lifecycle/tray specification and system
architecture. The card/spec still say TODO/draft; this slice follows the owner's
2026-12-09 acceptance and implementation authorization in the task prompt.
Graph discovery tools were unavailable; bounded local reads were used.

Eight regression tests were written before production code. The standalone
tests-only compile reached RED before production implementation: undeclared
TrayCommandRouter, Admission and AppCommand (44 E0433 errors, exit 1).
The implementation now uses fixed arrays, typed admission outcomes, FIFO drain,
generation replacement and terminal shutdown. No production effects are called.

## Design and integration contract

Use fixed arrays for both pending commands and accepted delivery IDs. Preserve
accepted IDs after draining, including unordered IDs, so old deliveries cannot
execute again. If the generation's deduplication ledger fills, refuse new IDs
with `DeduplicationFull` rather than allocate or forget replay protection. The
future source must retire that registration and explicitly advance generation;
generation replacement discards pending work and the ledger. Shutdown is terminal.
No automatic generation rollover or native tray API selection is introduced.

The App-local raw ID mapping is 1 = OpenSettings, 2 = RestoreDesktopIcons,
3 = Quit. These are typed intents only, not implemented UI or recovery effects;
the future Shell source must translate its selected API's IDs at integration.
Other menu inventory remains outside this slice. Drain must be called on the App
event loop; production Slint marshalling and thread verification remain unwired.

## Named tests

- `tray_command_is_delivered_once_on_app_event_loop`
- `stale_tray_generation_is_ignored`
- `unknown_tray_command_fails_closed`
- `commands_after_shutdown_are_ignored`
- `full_queue_refuses_without_blocking`
- `unordered_delivery_ids_are_deduplicated_after_drain`
- `deduplication_capacity_refuses_without_forgetting_deliveries`
- `zero_capacities_refuse_without_panicking`

## Commands and observed results

Every Cargo command uses this PowerShell setup (shared toolchain outside this
worktree, as directed by the owner; `<repo>` is the main repository):

```powershell
$env:CARGO_HOME='<repo>/.tools/cargo'
$env:RUSTUP_HOME='<repo>/.tools/rustup'
$env:PATH="$env:CARGO_HOME/bin;$env:PATH"
```

- `cmd /c "scripts\cargo-windows.cmd test -p drape-app --locked tray_commands"`:
  started with tests only; dependency compilation outlasted implementation.
  This command is not claimed as RED evidence.

- `rtk proxy rustc --edition=2024 --test crates/drape-app/src/tray_commands.rs --emit=metadata -o target/tray-commands-red.rmeta`:
  exit 1, 44 E0433 missing-API errors before implementation (RED).

The wrapper printed `'vswhere.exe' is not recognized as an internal or external
command` but continued dependency compilation. No sandbox denial was observed.
Final available wrapper output is recorded in the verification snapshot below.

## Not tested

Native tray registration, real Slint event-loop dispatch, keyboard/UIA/theme/DPI/
monitor behavior, desktop recovery and Windows resource/performance profiles.
Tests use only synthetic in-memory state; no desktop, Explorer, registry, real
user config or personal data is accessed. No native implementation is included.

## Open issues

Q-21 tray/backend selection remains open. Composition must choose finite queue
and ledger capacities, handle refusal, retire saturated generations, marshal
drains to the App event loop and unregister the source before loop exit. No
broader R0-09 acceptance or DONE status is claimed.

## Handoff ui-engineer -> orchestrator / qa

- Context: implement only the authorized typed tray router slice.
- Done: typed router and eight tests implemented; tests-first RED observed;
  checkpoint and available verification evidence persisted.
- Not done: native source, main wiring, actual UI/recovery effects and matrix.
- Contract/interface changed: App-local module only; no Core/shared interface.
- How to verify: locked drape-app tests, format check and all-target Clippy.
- Risks: deduplication exhaustion refuses work until a new generation; IDs and
  capacities require integration review. Orchestrator owns shared board/index
  updates; independent QA review is pending.

## Verification snapshot at handoff

- `cmd /c "scripts\cargo-windows.cmd test -p drape-app --locked tray_commands"`: exit 0.

```text
Compiling i-slint-core v1.13.1
   Compiling softbuffer v0.4.8
   Compiling toml_edit v0.23.10+spec-1.0.0
   Compiling muda v0.17.2
   Compiling drape-infrastructure v0.1.0 (<worktree>\crates\drape-infrastructure)
   Compiling slint-build v1.13.1
   Compiling slint-macros v1.13.1
   Compiling drape-ui v0.1.0 (<worktree>\crates\drape-ui)
   Compiling accesskit_windows v0.28.0
   Compiling drape-shell-windows v0.1.0 (<worktree>\crates\drape-shell-windows)
   Compiling accesskit_winit v0.28.0
   Compiling slint v1.13.1
   Compiling drape-app v0.1.0 (<worktree>\crates\drape-app)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 4m 55s
     Running unittests src\main.rs (target\debug\deps\drape_app-c01f648899422817.exe)

running 8 tests
test tray_commands::tests::zero_capacities_refuse_without_panicking ... ok
test tray_commands::tests::tray_command_is_delivered_once_on_app_event_loop ... ok
test tray_commands::tests::unordered_delivery_ids_are_deduplicated_after_drain ... ok
test tray_commands::tests::commands_after_shutdown_are_ignored ... ok
test tray_commands::tests::full_queue_refuses_without_blocking ... ok
test tray_commands::tests::unknown_tray_command_fails_closed ... ok
test tray_commands::tests::deduplication_capacity_refuses_without_forgetting_deliveries ... ok
test tray_commands::tests::stale_tray_generation_is_ignored ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 3 filtered out; finished in 0.17s

     Running tests\cli.rs (target\debug\deps\cli-ddb7ade793612bda.exe)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 2 filtered out; finished in 0.00s
```

- `cmd /c "scripts\cargo-windows.cmd test -p drape-app --locked"`: exit 0.

```text
Blocking waiting for file lock on build directory
    Finished `test` profile [unoptimized + debuginfo] target(s) in 1m 15s
     Running unittests src\main.rs (target\debug\deps\drape_app-c01f648899422817.exe)

running 11 tests
test tests::help_and_default_route_are_explicit ... ok
test tray_commands::tests::tray_command_is_delivered_once_on_app_event_loop ... ok
test tray_commands::tests::unknown_tray_command_fails_closed ... ok
test tests::restore_is_selected_before_ui_startup ... ok
test tray_commands::tests::unordered_delivery_ids_are_deduplicated_after_drain ... ok
test tests::unknown_and_combined_arguments_fail_closed ... ok
test tray_commands::tests::zero_capacities_refuse_without_panicking ... ok
test tray_commands::tests::commands_after_shutdown_are_ignored ... ok
test tray_commands::tests::deduplication_capacity_refuses_without_forgetting_deliveries ... ok
test tray_commands::tests::full_queue_refuses_without_blocking ... ok
test tray_commands::tests::stale_tray_generation_is_ignored ... ok

test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.73s

     Running tests\cli.rs (target\debug\deps\cli-ddb7ade793612bda.exe)

running 2 tests
test restore_reports_unavailable_without_starting_ui ... ok
test help_exits_successfully_and_unknown_argument_fails ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.85s
```

- `cmd /c "scripts\cargo-windows.cmd fmt -p drape-app -- --check"`: exit 0.

```text
(No additional output.)
```

- `cmd /c "scripts\cargo-windows.cmd clippy -p drape-app --all-targets --locked -- -D warnings"`: still running at handoff (session 70534); no final result observed.

```text
Blocking waiting for file lock on build directory
   Compiling stable_deref_trait v1.2.1
   Compiling cfg-if v1.0.5
   Compiling log v0.4.35
   Compiling simd-adler32 v0.3.10
   Compiling libm v0.2.16
   Compiling unicode-segmentation v1.13.3
   Compiling adler2 v2.0.1
    Checking serde_core v1.0.230
   Compiling crc32fast v1.5.6
    Checking windows-link v0.1.3
    Checking equivalent v1.0.3
   Compiling slotmap v1.1.1
   Compiling tinyvec v1.13.3
   Compiling yoke v0.8.4
    Checking arrayvec v0.7.8
   Compiling memmap2 v0.9.12
   Compiling miniz_oxide v0.9.1
   Compiling zerovec v0.11.9
   Compiling zerotrie v0.2.5
   Compiling convert_case v0.10.0
   Compiling miniz_oxide v0.8.9
   Compiling hashbrown v0.17.2
    Checking bytemuck v1.25.2
    Checking windows-strings v0.4.2
    Checking windows-result v0.3.4
   Compiling thiserror v2.0.21
   Compiling fdeflate v0.3.7
   Compiling num-traits v0.2.19
```

