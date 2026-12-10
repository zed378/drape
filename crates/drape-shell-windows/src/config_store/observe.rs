//! Bounded reads and backup listing (spec "Bounded observations").

use super::{FileToken, ManagedName, RevisionToken, Role, WindowsFileSystem};
use crate::config_filesystem::{FileStamp, map_io, open_read, reserve_read_bytes, stamp};
use drape_core::ports::{Cancellation, ConfigRead, FileSystemError};
use std::fs::File;
use std::io::Read;
use std::num::NonZeroUsize;
use std::os::windows::fs::MetadataExt;

fn check_cancelled(cancellation: &Cancellation) -> Result<(), FileSystemError> {
    if cancellation.is_cancelled() {
        Err(FileSystemError::Cancelled)
    } else {
        Ok(())
    }
}

fn check_supported(fs: &WindowsFileSystem, observed: &FileStamp) -> Result<(), FileSystemError> {
    if observed.volume != fs.root.volume() || observed.attributes & 0x10 != 0 || observed.links != 1
    {
        Err(FileSystemError::Unsupported)
    } else {
        Ok(())
    }
}

fn read_bounded(
    file: &mut File,
    before: &FileStamp,
    byte_limit: NonZeroUsize,
    cancellation: &Cancellation,
) -> Result<Vec<u8>, FileSystemError> {
    if before.size > byte_limit.get() as u64 {
        return Err(FileSystemError::TooLarge);
    }
    let size = usize::try_from(before.size).map_err(|_| FileSystemError::TooLarge)?;
    let mut bytes = Vec::new();
    reserve_read_bytes(&mut bytes, size)?;
    let mut scratch = [0u8; 8192];
    loop {
        check_cancelled(cancellation)?;
        let remaining = byte_limit.get() - bytes.len();
        let amount = if remaining == 0 {
            1
        } else {
            remaining.min(scratch.len())
        };
        let count = file.read(&mut scratch[..amount]).map_err(map_io)?;
        check_cancelled(cancellation)?;
        if count == 0 {
            break;
        }
        if remaining == 0 {
            return Err(FileSystemError::TooLarge);
        }
        reserve_read_bytes(&mut bytes, count)?;
        bytes.extend_from_slice(&scratch[..count]);
    }
    Ok(bytes)
}

pub(crate) fn read(
    fs: &WindowsFileSystem,
    file: &FileToken,
    byte_limit: NonZeroUsize,
    cancellation: &Cancellation,
) -> Result<ConfigRead<RevisionToken>, FileSystemError> {
    fs.check_file(file)?;
    let role = file.name.role();
    if !matches!(
        role,
        Role::Current | Role::Backup | Role::LegacyBackup | Role::Quarantine
    ) || ManagedName::parse(&file.name.basename()).as_ref() != Some(&file.name)
    {
        return Err(FileSystemError::InvalidToken);
    }
    check_cancelled(cancellation)?;
    let mut opened = open_read(&fs.path(&file.name))?;
    let before = stamp(&opened)?;
    if role != Role::Current
        && file.identity.as_ref().is_some_and(|expected| {
            expected.volume != before.volume || expected.identity != before.identity
        })
    {
        return Err(FileSystemError::InvalidToken);
    }
    check_supported(fs, &before)?;
    check_cancelled(cancellation)?;
    let bytes = read_bounded(&mut opened, &before, byte_limit, cancellation)?;
    let after = stamp(&opened)?;
    check_cancelled(cancellation)?;
    if before != after || bytes.len() as u64 != after.size {
        return Err(FileSystemError::Conflict);
    }
    let mut exact_bytes = Vec::new();
    reserve_read_bytes(&mut exact_bytes, bytes.len())?;
    exact_bytes.extend_from_slice(&bytes);
    let revision = RevisionToken {
        nonce: fs.nonce,
        role,
        stamp: after,
        bytes: exact_bytes,
        replaceable: role == Role::Current,
        current_epoch: fs.current_epoch,
    };
    Ok(ConfigRead { bytes, revision })
}

pub(crate) fn list_backups(
    fs: &WindowsFileSystem,
    entry_limit: NonZeroUsize,
    cancellation: &Cancellation,
) -> Result<Vec<FileToken>, FileSystemError> {
    check_cancelled(cancellation)?;
    let entries = std::fs::read_dir(fs.root.root()).map_err(map_io)?;
    let mut backups = Vec::new();
    for (index, entry) in entries.enumerate() {
        check_cancelled(cancellation)?;
        if index >= 8192 {
            return Err(FileSystemError::TooLarge);
        }
        let entry = entry.map_err(map_io)?;
        let basename = entry.file_name();
        let Some(name) = basename
            .to_str()
            .and_then(ManagedName::parse)
            .filter(ManagedName::is_backup)
        else {
            continue;
        };
        let path = fs.path(&name);
        let metadata = match std::fs::symlink_metadata(&path).map_err(map_io) {
            Ok(metadata) => metadata,
            Err(FileSystemError::NotFound) => continue,
            Err(error) => return Err(error),
        };
        if !metadata.is_file() || metadata.file_attributes() & 0x400 != 0 {
            continue;
        }
        if backups.len() >= entry_limit.get() {
            return Err(FileSystemError::TooLarge);
        }
        let opened = match open_read(&path) {
            Ok(opened) => opened,
            Err(FileSystemError::NotFound) => continue,
            Err(error) => return Err(error),
        };
        let observed = stamp(&opened)?;
        check_supported(fs, &observed)?;
        check_cancelled(cancellation)?;
        backups
            .try_reserve_exact(1)
            .map_err(|_| FileSystemError::Unavailable)?;
        backups.push((
            observed.written,
            name.basename(),
            FileToken {
                nonce: fs.nonce,
                name,
                identity: Some(observed),
            },
        ));
    }
    check_cancelled(cancellation)?;
    backups.sort_unstable_by(|left, right| {
        right
            .0
            .cmp(&left.0)
            .then_with(|| left.1.encode_utf16().cmp(right.1.encode_utf16()))
    });
    check_cancelled(cancellation)?;
    Ok(backups.into_iter().map(|(_, _, token)| token).collect())
}

#[cfg(test)]
mod tests {
    use super::super::{ManagedName, Role, test_root::TestRoot};
    use super::*;
    use crate::config_filesystem::{open_read, stamp};
    use drape_core::domain::Guid;
    use drape_core::ports::FileSystem;
    use std::fs::{self, File, OpenOptions};
    use std::io::Write;
    use std::os::windows::fs::OpenOptionsExt;
    use std::time::{Duration, UNIX_EPOCH};

    fn limit(value: usize) -> NonZeroUsize {
        NonZeroUsize::new(value).unwrap()
    }

    fn guid(value: u8) -> Guid {
        Guid::parse(&format!("00000000-0000-0000-0000-{value:012x}")).unwrap()
    }

    fn token(fs: &WindowsFileSystem, name: ManagedName) -> FileToken {
        let identity = Some(stamp(&open_read(&fs.path(&name)).unwrap()).unwrap());
        FileToken {
            nonce: fs.nonce,
            name,
            identity,
        }
    }

    fn put(fs: &WindowsFileSystem, name: &ManagedName, seconds: u64) {
        let mut file = File::create(fs.path(name)).unwrap();
        file.write_all(b"backup bytes").unwrap();
        file.set_modified(UNIX_EPOCH + Duration::from_secs(seconds))
            .unwrap();
    }

    #[test]
    fn read_current_backup_and_quarantine_tokens_return_exact_bytes() {
        let root = TestRoot::new("observe-read");
        let mut fs = WindowsFileSystem::open(&root.0).unwrap();
        fs.current_epoch = 9;
        let bytes = [0, 255, 13, 10, 42].repeat(1800);
        for name in [
            ManagedName::Current,
            ManagedName::Backup(guid(1)),
            ManagedName::LegacyBackup("config-20261209-120000.json".into()),
            ManagedName::Quarantine(guid(2)),
        ] {
            fs::write(fs.path(&name), &bytes).unwrap();
            let file = if name == ManagedName::Current {
                fs.current_config()
            } else {
                token(&fs, name.clone())
            };
            let read = read(&fs, &file, limit(bytes.len()), &Cancellation::default()).unwrap();
            assert_eq!(read.bytes, bytes);
            assert_eq!(read.revision.bytes, bytes);
            assert_eq!(read.revision.nonce, fs.nonce);
            assert_eq!(read.revision.role, name.role());
            assert_eq!(read.revision.replaceable, name.role() == Role::Current);
            assert_eq!(read.revision.current_epoch, 9);
            assert_eq!(
                read.revision.stamp,
                file.identity
                    .unwrap_or_else(|| stamp(&open_read(&fs.path(&name)).unwrap()).unwrap())
            );
        }
    }

    #[test]
    fn read_rejects_foreign_token_and_unreadable_roles() {
        let root = TestRoot::new("observe-tokens");
        let fs = WindowsFileSystem::open(&root.0).unwrap();
        let foreign = WindowsFileSystem::open(&root.0).unwrap();
        let cancel = Cancellation::default();
        assert_eq!(
            read(&fs, &foreign.current_config(), limit(20), &cancel),
            Err(FileSystemError::InvalidToken)
        );
        for name in [
            ManagedName::Lock,
            ManagedName::Temporary(guid(1)),
            ManagedName::LegacyBackup("../config.json".into()),
        ] {
            let file = FileToken {
                nonce: fs.nonce,
                name,
                identity: None,
            };
            assert_eq!(
                read(&fs, &file, limit(20), &cancel),
                Err(FileSystemError::InvalidToken)
            );
        }
        for name in [
            ManagedName::Backup(guid(2)),
            ManagedName::Quarantine(guid(3)),
        ] {
            fs::write(fs.path(&name), b"abc").unwrap();
            let file = token(&fs, name);
            for volume_mismatch in [false, true] {
                let mut stale = file.clone();
                let observed = stale.identity.as_mut().unwrap();
                if volume_mismatch {
                    observed.volume ^= 1;
                } else {
                    observed.identity ^= 1;
                }
                assert_eq!(
                    read(&fs, &stale, limit(20), &cancel),
                    Err(FileSystemError::InvalidToken)
                );
            }
        }
    }

    #[test]
    fn read_bound_and_cancellation_are_distinct_and_file_unchanged() {
        let root = TestRoot::new("observe-bounds");
        let fs = WindowsFileSystem::open(&root.0).unwrap();
        let file = fs.current_config();
        let cancel = Cancellation::default();
        assert_eq!(
            read(&fs, &file, limit(3), &cancel),
            Err(FileSystemError::NotFound)
        );
        fs::write(fs.path(&file.name), b"abc").unwrap();
        assert_eq!(
            read(&fs, &file, limit(2), &cancel),
            Err(FileSystemError::TooLarge)
        );
        assert_eq!(read(&fs, &file, limit(3), &cancel).unwrap().bytes, b"abc");
        cancel.cancel();
        assert_eq!(
            read(&fs, &file, limit(2), &cancel),
            Err(FileSystemError::Cancelled)
        );
        assert_eq!(fs::read(fs.path(&file.name)).unwrap(), b"abc");
    }

    #[test]
    fn list_backups_orders_by_write_time_then_name_and_includes_legacy() {
        let root = TestRoot::new("observe-order");
        let fs = WindowsFileSystem::open(&root.0).unwrap();
        let old = ManagedName::Backup(guid(1));
        let first = ManagedName::LegacyBackup("config-20261209-120000.json".into());
        let second = ManagedName::Backup(guid(2));
        let third = ManagedName::Backup(guid(3));
        put(&fs, &old, 1000);
        for name in [&third, &second, &first] {
            put(&fs, name, 2000);
        }
        let files = list_backups(&fs, limit(4), &Cancellation::default()).unwrap();
        assert_eq!(
            files
                .iter()
                .map(|file| file.name.clone())
                .collect::<Vec<_>>(),
            [first, second, third, old]
        );
        for file in files {
            assert_eq!(file.nonce, fs.nonce);
            assert_eq!(
                file.identity,
                Some(stamp(&open_read(&fs.path(&file.name)).unwrap()).unwrap())
            );
            assert_eq!(
                read(&fs, &file, limit(12), &Cancellation::default())
                    .unwrap()
                    .bytes,
                b"backup bytes"
            );
        }
    }

    #[test]
    fn list_backups_over_entry_limit_is_too_large_not_truncated() {
        let root = TestRoot::new("observe-count");
        let fs = WindowsFileSystem::open(&root.0).unwrap();
        for id in [1, 2] {
            put(&fs, &ManagedName::Backup(guid(id)), 1000);
        }
        assert_eq!(
            list_backups(&fs, limit(1), &Cancellation::default()),
            Err(FileSystemError::TooLarge)
        );
        assert_eq!(
            list_backups(&fs, limit(2), &Cancellation::default())
                .unwrap()
                .len(),
            2
        );
    }

    #[test]
    fn list_backups_ignores_unrelated_and_temporary_names() {
        let root = TestRoot::new("observe-filter");
        let fs = WindowsFileSystem::open(&root.0).unwrap();
        for name in [
            ManagedName::Current,
            ManagedName::Lock,
            ManagedName::Temporary(guid(1)),
            ManagedName::Quarantine(guid(2)),
        ] {
            put(&fs, &name, 1000);
        }
        fs::write(root.0.join("unrelated.json"), b"untouched").unwrap();
        let directory = fs.path(&ManagedName::Backup(guid(4)));
        fs::create_dir(&directory).unwrap();
        let backup = ManagedName::Backup(guid(3));
        put(&fs, &backup, 1000);
        let files = list_backups(&fs, limit(1), &Cancellation::default()).unwrap();
        assert_eq!(
            files.iter().map(|file| &file.name).collect::<Vec<_>>(),
            [&backup]
        );
        assert_eq!(
            fs::read(root.0.join("unrelated.json")).unwrap(),
            b"untouched"
        );
        fs::remove_dir(directory).unwrap();
    }

    #[test]
    fn list_backups_cancellation_and_conflicting_open_are_errors() {
        let root = TestRoot::new("observe-list-errors");
        let fs = WindowsFileSystem::open(&root.0).unwrap();
        let cancel = Cancellation::default();
        cancel.cancel();
        assert_eq!(
            list_backups(&fs, limit(1), &cancel),
            Err(FileSystemError::Cancelled)
        );
        let name = ManagedName::Backup(guid(1));
        put(&fs, &name, 1000);
        let writer = OpenOptions::new()
            .write(true)
            .share_mode(7)
            .open(fs.path(&name))
            .unwrap();
        assert_eq!(
            list_backups(&fs, limit(1), &Cancellation::default()),
            Err(FileSystemError::Conflict)
        );
        assert_eq!(
            read(
                &fs,
                &FileToken {
                    nonce: fs.nonce,
                    name,
                    identity: None
                },
                limit(12),
                &Cancellation::default()
            ),
            Err(FileSystemError::Conflict)
        );
        drop(writer);
        assert_eq!(
            list_backups(&fs, limit(1), &Cancellation::default())
                .unwrap()
                .len(),
            1
        );
    }

    #[test]
    fn observation_policy_rejects_directory_hard_link_and_other_volume() {
        let root = TestRoot::new("observe-hardlinks");
        fs::write(root.0.join(ManagedName::Current.basename()), b"abc").unwrap();
        let fs = WindowsFileSystem::open(&root.0).unwrap();
        let observed = stamp(&open_read(&fs.path(&ManagedName::Current)).unwrap()).unwrap();
        assert_eq!(check_supported(&fs, &observed), Ok(()));
        for invalid in [
            FileStamp {
                links: 2,
                ..observed.clone()
            },
            FileStamp {
                attributes: observed.attributes | 0x10,
                ..observed.clone()
            },
            FileStamp {
                volume: observed.volume ^ 1,
                ..observed
            },
        ] {
            assert_eq!(
                check_supported(&fs, &invalid),
                Err(FileSystemError::Unsupported)
            );
        }
        assert_eq!(fs::read(fs.path(&ManagedName::Current)).unwrap(), b"abc");
    }
    #[test]
    fn list_backups_counts_unrelated_entries_towards_scan_limit() {
        let root = TestRoot::new("observe-scan");
        let fs = WindowsFileSystem::open(&root.0).unwrap();
        for index in 0..8192 {
            File::create(root.0.join(format!("unrelated-{index}"))).unwrap();
        }
        assert!(
            list_backups(&fs, limit(1), &Cancellation::default())
                .unwrap()
                .is_empty()
        );
        File::create(root.0.join("one-more")).unwrap();
        assert_eq!(
            list_backups(&fs, limit(1), &Cancellation::default()),
            Err(FileSystemError::TooLarge)
        );
    }
}
