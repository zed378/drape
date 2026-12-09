//! Candidate Win32 mechanism for owner-operated checkpointed VMs only.
use super::*;
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GetClassNameW, GetParent, GetShellWindow, GetWindowThreadProcessId,
    IsWindowVisible, SMTO_ABORTIFHUNG, SMTO_BLOCK, SendMessageTimeoutW, WM_COMMAND,
};

const MARKER: &str = "drape-r0-05-spike.marker";
const LOCK: &str = "drape-r0-05-spike.lock";
const MAX_NODES: usize = 4096;
const MAX_DEPTH: usize = 16;
const POLLS: u32 = 20;
const POLL_MS: u64 = 10;
const DISPATCH_MS: u32 = 500;

fn row(iteration: u32, step: &str, start: Instant, state: &str, retries: u32, detail: &str) {
    // A broken CSV pipe must not panic and strand an owned hide.
    let _ = writeln!(
        std::io::stdout().lock(),
        "{}",
        csv_row(
            iteration,
            step,
            start.elapsed().as_micros(),
            state,
            retries,
            detail
        )
    );
}

fn class(hwnd: HWND) -> String {
    let mut text = [0u16; 256];
    // SAFETY: hwnd is borrowed, text is writable for this synchronous call; no handle is destroyed.
    let count = unsafe { GetClassNameW(hwnd, &mut text) };
    String::from_utf16_lossy(&text[..count.max(0) as usize])
}

fn pid(hwnd: HWND) -> u32 {
    let mut pid = 0;
    // SAFETY: hwnd is borrowed and pid remains writable for the synchronous call.
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    pid
}

fn children(parent: Option<HWND>, nodes: &mut usize) -> Result<Vec<HWND>, String> {
    let mut result = Vec::new();
    let mut after = None;
    loop {
        // SAFETY: parent/after are borrowed transient HWNDs; null class/title matches all children.
        let next = unsafe { FindWindowExW(parent, after, None, None) };
        let Ok(next) = next else { break };
        if next.0.is_null() {
            break;
        }
        *nodes += 1;
        if *nodes > MAX_NODES {
            return Err("discovery node bound exhausted".into());
        }
        result.push(next);
        after = Some(next);
    }
    Ok(result)
}

fn discover(iteration: u32) -> Result<Observation, String> {
    let start = Instant::now();
    // SAFETY: GetShellWindow has no pointer or ownership preconditions; returned HWND is borrowed.
    let shell = unsafe { GetShellWindow() };
    if shell.0.is_null() {
        return Err("interactive shell unavailable".into());
    }
    let shell_pid = pid(shell);
    if shell_pid == 0 {
        return Err("shell identity unavailable".into());
    }
    let mut nodes = 0;
    let roots = children(None, &mut nodes)?;
    row(
        iteration,
        "discover_roots",
        start,
        "unknown",
        0,
        "Progman_or_WorkerW_candidates",
    );
    let scan = Instant::now();
    let mut stack = Vec::new();
    for root in roots {
        if pid(root) == shell_pid && matches!(class(root).as_str(), "Progman" | "WorkerW") {
            stack.push((root, 0));
        }
    }
    let mut found = Vec::new();
    while let Some((window, depth)) = stack.pop() {
        if depth > MAX_DEPTH {
            return Err("discovery depth bound exhausted".into());
        }
        let descendants = children(Some(window), &mut nodes)?;
        if class(window) == "SHELLDLL_DefView" && pid(window) == shell_pid {
            for child in &descendants {
                // SAFETY: child is borrowed, returned parent is borrowed; no ownership transfer.
                let parent = unsafe { GetParent(*child) }.map_err(|e| e.to_string())?;
                if class(*child) == "SysListView32" && pid(*child) == shell_pid && parent == window
                {
                    found.push(HostId {
                        view: window.0 as usize,
                        list: child.0 as usize,
                        pid: shell_pid,
                    });
                }
            }
        }
        stack.extend(descendants.into_iter().map(|h| (h, depth + 1)));
    }
    row(
        iteration,
        "discover_descendants",
        scan,
        "unknown",
        0,
        "DefView_and_SysListView32",
    );
    if found.len() != 1 {
        return Err("desktop discovery absent or ambiguous; no guessed target".into());
    }
    let host = found[0];
    // SAFETY: freshly discovered list HWND is borrowed. Visibility is only an experimental signal.
    let visible = unsafe { IsWindowVisible(HWND(host.list as *mut _)) }.as_bool();
    row(
        iteration,
        "visibility",
        start,
        if visible { "visible" } else { "hidden" },
        0,
        "IsWindowVisible_candidate_only",
    );
    Ok(Observation { host, visible })
}

struct Harness {
    iteration: u32,
    marker: Option<Marker>,
    file: Option<File>,
    _lock: Option<File>,
}

impl Harness {
    fn open(mutating: bool) -> Result<Self, String> {
        let mut harness = Self {
            iteration: 0,
            marker: None,
            file: None,
            _lock: None,
        };
        if !mutating {
            return Ok(harness);
        }
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(LOCK)
            .map_err(|e| e.to_string())?;
        lock.try_lock()
            .map_err(|_| "another harness owns this working directory")?;
        harness._lock = Some(lock);
        match OpenOptions::new().read(true).write(true).open(MARKER) {
            Ok(mut file) => {
                let mut text = String::new();
                (&mut file)
                    .take(257)
                    .read_to_string(&mut text)
                    .map_err(|e| e.to_string())?;
                harness.marker = Some(
                    parse_marker(&text)
                        .ok_or("unrecognized marker preserved; manual recovery required")?,
                );
                harness.file = Some(file);
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.to_string()),
        }
        Ok(harness)
    }

    fn save(&mut self, phase: Phase) -> Result<(), String> {
        let mut marker = self.marker.ok_or("missing marker")?;
        marker.phase = phase;
        let text = format_marker(marker);
        let file = self.file.as_mut().ok_or("missing marker file")?;
        file.seek(SeekFrom::Start(0))
            .and_then(|_| file.write_all(text.as_bytes()))
            .and_then(|_| file.set_len(text.len() as u64))
            .and_then(|_| file.sync_all())
            .map_err(|e| e.to_string())?;
        self.marker = Some(marker);
        Ok(())
    }
}

impl Desktop for Harness {
    fn observe(&mut self, step: &str) -> Result<Observation, String> {
        let start = Instant::now();
        let result = discover(self.iteration);
        let state = match &result {
            Ok(o) if o.visible => "visible",
            Ok(_) => "hidden",
            Err(_) => "unknown",
        };
        row(
            self.iteration,
            step,
            start,
            state,
            0,
            if result.is_ok() {
                "ok"
            } else {
                "discovery_failed"
            },
        );
        result
    }

    fn marker(&self) -> Option<Marker> {
        self.marker
    }

    fn prepare(&mut self, host: HostId) -> Result<(), String> {
        let start = Instant::now();
        if self.marker.is_some() {
            return Err("pending marker prohibits hide".into());
        }
        self.file = Some(
            OpenOptions::new()
                .write(true)
                .read(true)
                .create_new(true)
                .open(MARKER)
                .map_err(|e| e.to_string())?,
        );
        self.marker = Some(Marker {
            host,
            phase: Phase::Prepared,
        });
        self.save(Phase::Prepared)?;
        row(
            self.iteration,
            "durable_intent",
            start,
            "visible",
            0,
            "sync_all_before_hide",
        );
        Ok(())
    }

    fn change(&mut self, target_visible: bool) -> Result<(), String> {
        let marker = self.marker.ok_or("no marker")?;
        if marker.phase == Phase::Unsettled {
            return Err("unsettled command prohibits further dispatch".into());
        }
        let before = self.observe("pre_command_read")?;
        if before.host != marker.host {
            return Err("host identity changed; manual recovery required".into());
        }
        if before.visible == target_visible {
            return Err("state changed externally; no toggle".into());
        }
        if target_visible && !restore_eligible(before.visible, Some(marker), before.host) {
            return Err("restore not authorized".into());
        }
        if !target_visible && marker.phase != Phase::Prepared {
            return Err("hide not prepared".into());
        }
        self.save(Phase::Unsettled)?;
        // The measured window includes durable dispatch intent and a final rediscovery/read.
        let race = Instant::now();
        let fresh = self.observe("execution_read")?;
        if fresh.host != before.host || fresh.visible != before.visible {
            return Err("execution snapshot changed; manual recovery required".into());
        }
        let dispatch = Instant::now();
        let read_to_command_us = race.elapsed().as_micros();
        let mut response = 0;
        // SAFETY: freshly validated DefView HWND is borrowed, scalar WM_COMMAND contains no pointers;
        // response is writable during this bounded synchronous call on the CLI thread. No FFI callback.
        let settled = unsafe {
            SendMessageTimeoutW(
                HWND(fresh.host.view as *mut _),
                WM_COMMAND,
                WPARAM(0x7402),
                LPARAM(0),
                SMTO_ABORTIFHUNG | SMTO_BLOCK,
                DISPATCH_MS,
                Some(&mut response),
            )
        };
        let dispatch_us = dispatch.elapsed().as_micros();
        let _ = writeln!(std::io::stdout().lock(), "{}", csv_row(self.iteration, "read_to_command", read_to_command_us, if fresh.visible { "visible" } else { "hidden" }, 0, "upper_bound_includes_discovery_and_csv"));
        let _ = writeln!(std::io::stdout().lock(), "{}", csv_row(self.iteration, if target_visible { "restore_call" } else { "hide_call" }, dispatch_us, "unknown", 0, "synchronous_call_only"));
        row(
            self.iteration,
            if target_visible {
                "restore_dispatch"
            } else {
                "hide_dispatch"
            },
            dispatch,
            "unknown",
            0,
            "candidate_WM_COMMAND_0x7402",
        );
        if settled.0 == 0 {
            return Err("dispatch indeterminate; never replay; manual recovery required".into());
        }
        let detection = Instant::now();
        for attempt in 0..POLLS {
            let after = self.observe("read_after")?;
            if after.host != fresh.host {
                return Err("host replaced during settlement".into());
            }
            if after.visible == target_visible {
                self.save(if target_visible {
                    Phase::Safe
                } else {
                    Phase::Hidden
                })?;
                row(
                    self.iteration,
                    "detection_latency",
                    detection,
                    if after.visible { "visible" } else { "hidden" },
                    attempt,
                    "verified_candidate_signal",
                );
                return Ok(());
            }
            if attempt + 1 < POLLS {
                std::thread::sleep(Duration::from_millis(POLL_MS));
            }
        }
        Err("readback bound exhausted; no command retry; manual recovery required".into())
    }

    fn clear(&mut self) -> Result<(), String> {
        let start = Instant::now();
        // A durable Safe marker prevents cleanup failure from reopening restoration authority.
        self.save(Phase::Safe)?;
        self.file.take();
        std::fs::remove_file(MARKER).map_err(|e| e.to_string())?;
        self.marker = None;
        row(
            self.iteration,
            "marker_removed",
            start,
            "visible",
            0,
            "verified_restore_only",
        );
        Ok(())
    }
}

pub(super) fn run(options: Options) -> Result<(), String> {
    let mut harness = Harness::open(options.command != Command::Read)?;
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        match options.command {
            Command::Read => {
                harness.observe("read")?;
            }
            Command::Restore => {
                restore(&mut harness)?;
            }
            Command::Cycle | Command::Race => {
                for iteration in 1..=options.count {
                    harness.iteration = iteration;
                    let recovery = Instant::now();
                    cycle(&mut harness)?;
                    row(
                        iteration,
                        "cycle_total",
                        recovery,
                        "visible",
                        0,
                        if options.command == Command::Race {
                            "race_sample"
                        } else {
                            "cycle_sample"
                        },
                    );
                }
            }
        }
        Ok::<(), String>(())
    }))
    .unwrap_or_else(|_| Err("panic; best-effort restore follows".into()));
    if result.is_err() && harness.marker.is_some() {
        let start = Instant::now();
        let recovery = restore(&mut harness);
        row(
            harness.iteration,
            "error_recovery",
            start,
            if recovery.is_ok() {
                "visible"
            } else {
                "pending"
            },
            0,
            recovery.as_ref().err().map_or("restored", String::as_str),
        );
    }
    result
}
