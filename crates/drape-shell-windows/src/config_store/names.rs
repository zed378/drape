//! Managed basenames (spec table "Scope and layout"). Pure; no I/O.

use drape_core::domain::Guid;

/// Role of a managed file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Current,
    Lock,
    Temporary,
    Backup,
    LegacyBackup,
    Quarantine,
}

/// A recognised immediate child of the config root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManagedName {
    Current,
    Lock,
    Temporary(Guid),
    Backup(Guid),
    Quarantine(Guid),
    /// `config-YYYYMMDD-HHmmss.json`, kept verbatim and never renamed.
    LegacyBackup(String),
}

fn guid_text(guid: &Guid) -> String {
    let mut text = String::with_capacity(36);
    for (index, byte) in guid.as_bytes().iter().enumerate() {
        if [4, 6, 8, 10].contains(&index) {
            text.push('-');
        }
        text.push_str(&format!("{byte:02x}"));
    }
    text
}

fn guid_between(name: &str, prefix: &str, suffix: &str) -> Option<Guid> {
    let inner = name.strip_prefix(prefix)?.strip_suffix(suffix)?;
    // Canonical lowercase only, so one GUID has exactly one managed spelling.
    if inner.bytes().any(|b| b.is_ascii_uppercase()) {
        return None;
    }
    Guid::parse(inner).ok()
}

fn legacy(name: &str) -> bool {
    let Some(stamp) = name
        .strip_prefix("config-")
        .and_then(|n| n.strip_suffix(".json"))
    else {
        return false;
    };
    let b = stamp.as_bytes();
    if b.len() != 15
        || b[8] != b'-'
        || !b
            .iter()
            .enumerate()
            .all(|(i, c)| i == 8 || c.is_ascii_digit())
    {
        return false;
    }
    let num = |r: std::ops::Range<usize>| stamp[r].parse::<u32>().unwrap_or(u32::MAX);
    let (year, month, day) = (num(0..4), num(4..6), num(6..8));
    let (hour, minute, second) = (num(9..11), num(11..13), num(13..15));
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    year >= 1 && (1..=days).contains(&day) && hour < 24 && minute < 60 && second < 60
}

impl ManagedName {
    pub fn basename(&self) -> String {
        match self {
            Self::Current => "config.json".into(),
            Self::Lock => "config.writer.lock".into(),
            Self::Temporary(id) => format!("config-temp-{}.tmp", guid_text(id)),
            Self::Backup(id) => format!("config-backup-{}.json", guid_text(id)),
            Self::Quarantine(id) => format!("config-quarantine-{}.json", guid_text(id)),
            Self::LegacyBackup(name) => name.clone(),
        }
    }

    pub fn role(&self) -> Role {
        match self {
            Self::Current => Role::Current,
            Self::Lock => Role::Lock,
            Self::Temporary(_) => Role::Temporary,
            Self::Backup(_) => Role::Backup,
            Self::Quarantine(_) => Role::Quarantine,
            Self::LegacyBackup(_) => Role::LegacyBackup,
        }
    }

    /// Recognise an exact managed basename; anything else is not managed.
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "config.json" => return Some(Self::Current),
            "config.writer.lock" => return Some(Self::Lock),
            _ => {}
        }
        if let Some(id) = guid_between(name, "config-temp-", ".tmp") {
            return Some(Self::Temporary(id));
        }
        if let Some(id) = guid_between(name, "config-backup-", ".json") {
            return Some(Self::Backup(id));
        }
        if let Some(id) = guid_between(name, "config-quarantine-", ".json") {
            return Some(Self::Quarantine(id));
        }
        legacy(name).then(|| Self::LegacyBackup(name.to_owned()))
    }

    /// Backups eligible for `list_backups`: new GUID backups and legacy ones.
    pub fn is_backup(&self) -> bool {
        matches!(self, Self::Backup(_) | Self::LegacyBackup(_))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn guid() -> Guid {
        Guid::parse("0123abcd-4567-89ef-0123-456789abcdef").unwrap()
    }

    #[test]
    fn generated_names_round_trip() {
        for name in [
            ManagedName::Current,
            ManagedName::Lock,
            ManagedName::Temporary(guid()),
            ManagedName::Backup(guid()),
            ManagedName::Quarantine(guid()),
            ManagedName::LegacyBackup("config-20240229-235959.json".into()),
        ] {
            assert_eq!(ManagedName::parse(&name.basename()), Some(name));
        }
        assert_eq!(
            ManagedName::Backup(guid()).basename(),
            "config-backup-0123abcd-4567-89ef-0123-456789abcdef.json"
        );
    }

    #[test]
    fn unrecognised_or_non_canonical_names_are_rejected() {
        for name in [
            "config.JSON",
            "Config.json",
            "config-backup-0123ABCD-4567-89ef-0123-456789abcdef.json",
            "config-backup-0123abcd456789ef0123456789abcdef.json",
            "config-20230229-120000.json",
            "config-20241301-120000.json",
            "config-20240101-240000.json",
            "config-20240101-12000.json",
            "..\\config.json",
            "config.json:stream",
            "other.json",
        ] {
            assert_eq!(ManagedName::parse(name), None, "{name}");
        }
    }
}
