use super::*;

struct FakeDesktop {
    visible: bool,
    marker: Option<Marker>,
    commands: Vec<bool>,
    fail_prepare: bool,
    fail_read: bool,
}

const FAKE_HOST: HostId = HostId { view: 1, list: 2, pid: 3 };

impl Desktop for FakeDesktop {
    fn observe(&mut self, _: &str) -> Result<Observation, String> {
        if self.fail_read { return Err("synthetic read failure".into()); }
        Ok(Observation { host: FAKE_HOST, visible: self.visible })
    }
    fn marker(&self) -> Option<Marker> { self.marker }
    fn prepare(&mut self, host: HostId) -> Result<(), String> {
        if self.fail_prepare { return Err("synthetic durable-intent failure".into()); }
        self.marker = Some(Marker { host, phase: Phase::Prepared });
        Ok(())
    }
    fn change(&mut self, target: bool) -> Result<(), String> {
        self.commands.push(target);
        self.visible = target;
        self.marker.as_mut().unwrap().phase = if target { Phase::Safe } else { Phase::Hidden };
        Ok(())
    }
    fn clear(&mut self) -> Result<(), String> { self.marker = None; Ok(()) }
}

fn fake(visible: bool) -> FakeDesktop {
    FakeDesktop { visible, marker: None, commands: Vec::new(), fail_prepare: false, fail_read: false }
}

#[test]
fn synthetic_cycle_restores_only_after_durable_intent() {
    let mut desktop = fake(true);
    desktop.fail_prepare = true;
    assert!(cycle(&mut desktop).is_err());
    assert!(desktop.commands.is_empty());
    desktop.fail_prepare = false;
    cycle(&mut desktop).unwrap();
    assert_eq!(desktop.commands, [false, true]);
    assert!(desktop.visible);
    assert_eq!(desktop.marker, None);
    let mut hidden = fake(false);
    assert!(cycle(&mut hidden).is_err());
    assert!(hidden.commands.is_empty());
    assert_eq!(hidden.marker, None);
}

#[test]
fn unsettled_or_unreadable_recovery_never_dispatches() {
    for visible in [false, true] {
        let mut desktop = fake(visible);
        desktop.marker = Some(Marker { host: FAKE_HOST, phase: Phase::Unsettled });
        assert!(restore(&mut desktop).is_err());
        assert!(desktop.commands.is_empty());
        assert!(desktop.marker.is_some());
    }
    let mut desktop = fake(false);
    desktop.marker = Some(Marker { host: FAKE_HOST, phase: Phase::Hidden });
    desktop.fail_read = true;
    assert!(restore(&mut desktop).is_err());
    assert!(desktop.commands.is_empty());
    assert!(desktop.marker.is_some());
}

#[test]
fn mutating_commands_require_both_vm_flag_and_env() {
    for name in ["cycle", "race", "restore"] {
        for flag in [false, true] {
            for env in [None, Some("0"), Some("1")] {
                let mut args = vec![name.to_owned()];
                if name != "restore" {
                    args.extend(["--count".into(), "2".into()]);
                }
                if flag {
                    args.push("--i-am-in-a-checkpointed-vm".into());
                }
                let options = parse_args(&args).unwrap();
                assert_eq!(check_gate(&options, env).is_ok(), flag && env == Some("1"));
            }
        }
    }
    assert!(check_gate(&parse_args(&["read".into()]).unwrap(), None).is_ok());
}

#[test]
fn already_hidden_icons_are_never_toggled() {
    assert!(!hide_eligible(false, false));
    assert!(!hide_eligible(false, true));
    assert!(!hide_eligible(true, true));
    assert!(hide_eligible(true, false));
}

#[test]
fn restore_requires_marker_written_by_this_harness() {
    let host = HostId {
        view: 1,
        list: 2,
        pid: 3,
    };
    assert!(!restore_eligible(false, None, host));
    for phase in [Phase::Prepared, Phase::Unsettled, Phase::Safe] {
        assert!(!restore_eligible(false, Some(Marker { host, phase }), host));
    }
    let marker = Marker {
        host,
        phase: Phase::Hidden,
    };
    assert!(restore_eligible(false, Some(marker), host));
    assert!(!restore_eligible(true, Some(marker), host));
    assert!(!restore_eligible(
        false,
        Some(marker),
        HostId { pid: 4, ..host }
    ));
    assert_eq!(parse_marker(&format_marker(marker)), Some(marker));
    for invalid in [
        "",
        "legacy state",
        "DRAPE-R0-05 1 hidden 1 2 3 extra",
        "DRAPE-R0-05 1 hidden 0 2 3",
    ] {
        assert_eq!(parse_marker(invalid), None);
    }
}

#[test]
fn csv_rows_have_fixed_columns() {
    for detail in ["ok", "comma,quote\"and\nnewline", ""] {
        let row = csv_row(2, "read", 123, "visible", 0, detail);
        assert_eq!(row.split(',').count(), 6);
        assert!(!row.contains('\n'));
    }
}

#[test]
fn parser_rejects_unbounded_and_ambiguous_requests() {
    for args in [
        vec!["cycle"],
        vec!["cycle", "--count", "0"],
        vec!["race", "--count", "10001"],
        vec!["read", "--count", "2"],
        vec!["restore", "--unknown"],
        vec!["cycle", "--count", "2", "--count", "3"],
    ] {
        let args: Vec<_> = args.into_iter().map(str::to_owned).collect();
        assert!(parse_args(&args).is_err(), "{args:?}");
    }
}
