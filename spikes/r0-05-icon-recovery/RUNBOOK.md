# R0-05 native icon recovery experiment

This harness is NOT for the host machine. Only the OWNER runs the binary, inside a checkpointed Windows VM with a dedicated test account. Build and unit tests do not execute the harness. Production icon hiding remains disabled under Q-25 until measured evidence is approved.

## Prerequisites and build

1. Prepare Windows 10 22H2 x64 and Windows 11 23H2/24H2+ VMs. Take a checkpoint FIRST, before running any command below.
2. Use an interactive dedicated test account, normal privileges, with no Drape App/Guard running. Record exact `winver` build, DPI/scaling, monitor count and VM software. Include 100%, 150%, 200% and a mixed-scale two-monitor case where supported.
3. Build from the repository root using the configured local toolchain:

   ```powershell
   cmd /c "scripts\cargo-windows.cmd build --release --locked --manifest-path spikes/r0-05-icon-recovery/Cargo.toml"
   ```

4. Copy `spikes/r0-05-icon-recovery/target/release/drape-r0-05-icon-recovery-spike.exe` into a new empty VM working directory. Use that same directory for every command and recovery. The marker and lock belong only to this experiment; never use a user configuration directory. Do not run another copy from another directory.
5. In the VM PowerShell, set `$env:DRAPE_SPIKE_VM='1'`. Both this exact value and `--i-am-in-a-checkpointed-vm` are required for cycle, race and restore. These are acknowledgements, not VM detection.

## Procedure (owner in VM only)

1. Run `./drape-r0-05-icon-recovery-spike.exe read`. Expect discovery and visibility CSV rows. Compare the reported signal with the desktop context menu, View, Show desktop icons. If discovery is absent/ambiguous, stop and record the negative result.
2. Verify the gates: `cycle --count 1` without the flag must fail before mutation; remove the environment variable and repeat with the flag, also expecting refusal. Reinstate the variable. Prefix every subcommand below with `./drape-r0-05-icon-recovery-spike.exe`.
3. Start with icons visible. Run `cycle --count 1 --i-am-in-a-checkpointed-vm`. Expect durable intent, fresh discovery/read, hide dispatch, hidden readback, restore dispatch, visible readback and marker removal. Visually verify icons return. Repeat with `--count 100` after inspecting the first result.
4. Manually hide icons using the Windows desktop menu. Run the same single cycle. Expect nonzero exit, no toggle and icons still hidden. Restore them through the menu by hand.
5. Run `race --count 100 --i-am-in-a-checkpointed-vm`. This performs complete hide/restore cycles and emits `read_to_command` samples for both directions. Collect min/median/p95/max from CSV outside the harness. During a separate small run, manually change visibility through the menu; record missed/external changes, false classifications and any refusal. Stop at the first unexpected result and recover below. No observation can prove absence of an undetectable menu race.
6. Run `restore --i-am-in-a-checkpointed-vm` without a marker. Expect nonzero exit and no desktop command. An existing marker permits a command only for a verified hidden phase with matching current Explorer PID and HWNDs. Prepared, unsettled, malformed, host-replaced or foreign markers never authorize a toggle. Do not fabricate or edit a marker to force recovery.

CSV has six fixed columns, no header: `iteration,step,elapsed_us,state,retries,detail`. Each row times the named step in microseconds; details are sanitized to keep fixed columns. Errors also go to stderr; save that text and the process exit code. Do not pipe to a consumer that blocks: output is synchronous and affects timings. `read_to_command` is measured from the pre-dispatch revalidation read through final discovery/read to the synchronous send call; it is not an atomic read/set guarantee or a precise scheduler boundary. `detection_latency` measures polling through observed target visibility and marker persistence. `cycle_total` includes the whole transaction; derive restore latency from restore-read, dispatch, detection and cleanup rows, and also report end-to-end wall time.

## Experimental bounds

These are harness safeguards, NOT approved production policy: count 1..10000; at most 4096 discovered windows, depth 16; one candidate toggle per transition; synchronous dispatch timeout 500 ms; at most 20 readback probes spaced 10 ms (19 sleeps maximum); zero command retries. Report observed probe counts and elapsed times, including overruns from scheduling, discovery and file I/O. Neither native reads nor file I/O have a proven wall-clock deadline. Timeout does not establish non-execution, so an unsettled marker blocks every later command, including automatic recovery.

Discovery scans Progman/WorkerW candidates belonging to the current shell PID and their descendants, then requires exactly one DefView/direct SysListView32 pair. This deliberately fails closed for unfamiliar layouts. `IsWindowVisible` is only a candidate signal and may reflect ancestor visibility; compare it with actual desktop/menu state. The undocumented `WM_COMMAND 0x7402` is a candidate toggle, not a Windows setter.

## Manual Explorer restart and interruption cases

Only in the checkpointed VM, open Task Manager and restart Windows Explorer BY HAND. Never script process termination/restart. First test between completed cycles, then run `read` and a fresh single cycle: expect rediscovery rather than cached handles. For interruption during a cycle, the owner may terminate the harness by hand in Task Manager; this is not an independent Guard test. Record the last CSV step, marker phase and observed state. Restarting Explorer while a marker is pending may invalidate its PID/HWND identity; expect refusal and manual recovery. HWND/PID reuse, logoff/reboot, power loss, both-process loss, independent Guard readiness/death, authenticated coordination and durable directory entries are not established by this harness.

## Recovery

1. Stop testing after any error. The harness attempts bounded recovery on errors/panic if it has a marker, exits nonzero, and keeps evidence unless visible restoration is verified. Forced termination cannot run this path.
2. In the SAME VM working directory run `./drape-r0-05-icon-recovery-spike.exe restore --i-am-in-a-checkpointed-vm` with `DRAPE_SPIKE_VM=1`. A verified hidden marker can authorize one fresh restore; unverified/unsettled dispatch requires manual recovery instead of replay. Keep the marker on refusal.
3. Use the desktop context menu, View, Show desktop icons, by hand if needed. Run `read` and compare the observation. Preserve pending CSV/marker evidence; do not clear it merely because a command timed out.
4. `drape-app --restore-desktop` is the product recovery entry point, independent of Slint startup. It does NOT consume this spike marker; production native hiding is disabled and it is not a fallback toggle for this experiment. Unsupported/legacy product records stay read-only under Q-26; follow their manual guidance.
5. Revert the VM checkpoint if recovery is uncertain. Never try host registry changes or automated Explorer restart. After a successful, verified restore the harness removes only its own marker; its empty lock file remains for consistent locking.

## Results and return handoff

| OS / exact build | DPI / monitors | command / count | observed baseline/menu | read-command min/median/p95/max us | detection us / probes | recovery us / probes | retries / timeout | external changes missed | final state / marker | verdict |
|---|---|---|---|---|---|---|---|---|---|---|
| Not measured | | | | | | | | | | |

Paste the complete CSV, stderr, exit codes, setup metadata and the filled table into a new dated file in `MEMORY/records/`, and send its path to the orchestrator/qa for review. Preserve raw measurements and negative results. List anything not determined, especially settlement, identity reuse, detection limits, storage durability, read-to-command races and missing platform cases. Owner approval of acceptable numbers and a separate production contract review are still required; this harness implements no Guard or product recovery coordinator.
