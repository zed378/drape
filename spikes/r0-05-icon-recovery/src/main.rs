//! Isolated R0-05 VM experiment. Never linked into the product.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Command {
    Read,
    Cycle,
    Race,
    Restore,
}

struct Options {
    command: Command,
    count: u32,
    vm_flag: bool,
}

fn parse_args(args: &[String]) -> Result<Options, String> {
    let command = match args.first().map(String::as_str) {
        Some("read") => Command::Read,
        Some("cycle") => Command::Cycle,
        Some("race") => Command::Race,
        Some("restore") => Command::Restore,
        _ => return Err("usage: read | cycle --count N | race --count N | restore; mutations require --i-am-in-a-checkpointed-vm and DRAPE_SPIKE_VM=1".into()),
    };
    let mut count = None;
    let mut vm_flag = false;
    let mut rest = args.iter().skip(1);
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--i-am-in-a-checkpointed-vm" if !vm_flag => vm_flag = true,
            "--count" if count.is_none() && matches!(command, Command::Cycle | Command::Race) => {
                let value = rest
                    .next()
                    .ok_or("missing count")?
                    .parse::<u32>()
                    .map_err(|_| "invalid count")?;
                if !(1..=10_000).contains(&value) {
                    return Err("count must be 1..=10000".into());
                }
                count = Some(value);
            }
            _ => return Err("unknown, duplicate or misplaced argument".into()),
        }
    }
    if matches!(command, Command::Cycle | Command::Race) && count.is_none() {
        return Err("--count is required".into());
    }
    Ok(Options {
        command,
        count: count.unwrap_or(1),
        vm_flag,
    })
}

fn check_gate(options: &Options, env: Option<&str>) -> Result<(), String> {
    if options.command != Command::Read && !(options.vm_flag && env == Some("1")) {
        return Err("VM gates missing; no desktop command or marker write attempted".into());
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct HostId {
    view: usize,
    list: usize,
    pid: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Prepared,
    Hidden,
    Unsettled,
    Safe,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Marker {
    host: HostId,
    phase: Phase,
}

fn hide_eligible(visible: bool, marker_exists: bool) -> bool {
    visible && !marker_exists
}

fn restore_eligible(visible: bool, marker: Option<Marker>, host: HostId) -> bool {
    !visible && marker.is_some_and(|m| m.host == host && m.phase == Phase::Hidden)
}

fn format_marker(marker: Marker) -> String {
    let phase = match marker.phase {
        Phase::Prepared => "prepared",
        Phase::Hidden => "hidden",
        Phase::Unsettled => "unsettled",
        Phase::Safe => "safe",
    };
    format!(
        "DRAPE-R0-05 1 {phase} {} {} {}\n",
        marker.host.view, marker.host.list, marker.host.pid
    )
}

fn parse_marker(text: &str) -> Option<Marker> {
    if text.len() > 256 {
        return None;
    }
    let parts: Vec<_> = text.split_whitespace().collect();
    if parts.len() != 6 || parts[0] != "DRAPE-R0-05" || parts[1] != "1" {
        return None;
    }
    let phase = match parts[2] {
        "prepared" => Phase::Prepared,
        "hidden" => Phase::Hidden,
        "unsettled" => Phase::Unsettled,
        "safe" => Phase::Safe,
        _ => return None,
    };
    let host = HostId {
        view: parts[3].parse().ok()?,
        list: parts[4].parse().ok()?,
        pid: parts[5].parse().ok()?,
    };
    (host.view != 0 && host.list != 0 && host.pid != 0).then_some(Marker { host, phase })
}

fn csv_row(
    iteration: u32,
    step: &str,
    micros: u128,
    state: &str,
    retries: u32,
    detail: &str,
) -> String {
    let clean = |s: &str| s.replace([',', '\r', '\n', '"'], "_");
    format!(
        "{},{},{},{},{},{}",
        iteration,
        clean(step),
        micros,
        clean(state),
        retries,
        clean(detail)
    )
}

#[derive(Clone, Copy)]
struct Observation {
    host: HostId,
    visible: bool,
}

trait Desktop {
    fn observe(&mut self, step: &str) -> Result<Observation, String>;
    fn marker(&self) -> Option<Marker>;
    fn prepare(&mut self, host: HostId) -> Result<(), String>;
    fn change(&mut self, target_visible: bool) -> Result<(), String>;
    fn clear(&mut self) -> Result<(), String>;
}

fn restore(desktop: &mut impl Desktop) -> Result<(), String> {
    let marker = desktop
        .marker()
        .ok_or("restore requires a valid harness marker")?;
    let now = desktop.observe("restore_read")?;
    if marker.host != now.host {
        return Err("host changed; manual recovery required".into());
    }
    if now.visible {
        // An unsettled command may still execute later; observation alone cannot close it.
        if marker.phase == Phase::Unsettled {
            return Err("unsettled command; manual recovery required".into());
        }
        return desktop.clear();
    }
    if !restore_eligible(now.visible, Some(marker), now.host) {
        return Err("no verified hide certificate; manual recovery required".into());
    }
    desktop.change(true)?;
    desktop.clear()
}

fn cycle(desktop: &mut impl Desktop) -> Result<(), String> {
    let baseline = desktop.observe("baseline")?;
    if !hide_eligible(baseline.visible, desktop.marker().is_some()) {
        return Err("pre-hidden icons or pending marker; no toggle".into());
    }
    desktop.prepare(baseline.host)?;
    desktop.change(false)?;
    restore(desktop)
}

fn main() {
    let result = (|| {
        let options = parse_args(&std::env::args().skip(1).collect::<Vec<_>>())?;
        check_gate(&options, std::env::var("DRAPE_SPIKE_VM").ok().as_deref())?;
        #[cfg(windows)]
        {
            native::run(options)
        }
        #[cfg(not(windows))]
        {
            let _ = options;
            Err::<(), String>("Windows-only VM harness".into())
        }
    })();
    if let Err(error) = result {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

#[cfg(windows)]
mod native;

#[cfg(test)]
mod tests;
