//! Publication of a synced temporary (spec "Publication and quarantine", "Outcome classification").

use super::{
    FileToken, ManagedName, RevisionToken, Role, TemporaryToken, WindowsFileSystem, WriterToken,
};
use crate::config_filesystem::{FileStamp, map_io, open_read, reserve_read_bytes, stamp};
use crate::config_publication::{
    CallOutcome, CurrentObservation, EntryObservation, ExactMatch, NamespaceEvidence,
    PublicationDecision, PublicationGate, PublicationKind, TemporaryState, Verification,
};
use drape_core::ports::{
    CommitDurability, ConfigCommit, ConfigCommitOutcome, ConfigCommitReceipt, FileSystemError,
};
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::windows::{ffi::OsStrExt, fs::OpenOptionsExt};
use std::path::Path;
use windows::Win32::Storage::FileSystem::{MOVEFILE_WRITE_THROUGH, MoveFileExW, ReplaceFileW};
use windows::core::PCWSTR;

const DOCUMENT_LIMIT: usize = 16 * 1024 * 1024;
const EXACT: ExactMatch = ExactMatch {
    identity: Verification::Verified,
    bytes: Verification::Verified,
};

struct NativePublisher;

impl Publisher for NativePublisher {
    fn move_new(&self, temporary: &Path, current: &Path) -> Result<(), u32> {
        let temporary = wide(temporary);
        let current = wide(current);
        // SAFETY: Both owned, NUL-terminated buffers outlive this synchronous
        // call on the persistence worker. No handles or pointers are retained.
        unsafe {
            MoveFileExW(
                PCWSTR(temporary.as_ptr()),
                PCWSTR(current.as_ptr()),
                MOVEFILE_WRITE_THROUGH,
            )
        }
        .map_err(|error| error.code().0 as u32 & 0xffff)
    }

    fn replace(&self, temporary: &Path, current: &Path) -> Result<(), u32> {
        let temporary = wide(temporary);
        let current = wide(current);
        // SAFETY: Both owned buffers remain live through the synchronous call.
        // NULL backup and reserved pointers transfer no resources; the verified
        // exclusive backup is independent of ReplaceFileW.
        unsafe {
            ReplaceFileW(
                PCWSTR(current.as_ptr()),
                PCWSTR(temporary.as_ptr()),
                PCWSTR::null(),
                Default::default(),
                None,
                None,
            )
        }
        .map_err(|error| error.code().0 as u32 & 0xffff)
    }
}

fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain(Some(0)).collect()
}

fn io_error(error: std::io::Error) -> FileSystemError {
    if matches!(error.raw_os_error(), Some(80 | 183)) {
        FileSystemError::AlreadyExists
    } else {
        map_io(error)
    }
}

#[derive(PartialEq, Eq)]
struct Snapshot {
    stamp: FileStamp,
    bytes: Vec<u8>,
}

fn same_object(left: &FileStamp, right: &FileStamp) -> bool {
    left.volume == right.volume && left.identity == right.identity && left.links == right.links
}

fn read_file(file: &mut File, volume: u32, limit: usize) -> Result<Snapshot, FileSystemError> {
    let before = stamp(file)?;
    if before.volume != volume || before.links != 1 || before.attributes & 0x10 != 0 {
        return Err(FileSystemError::Unsupported);
    }
    if before.size > limit as u64 {
        return Err(FileSystemError::TooLarge);
    }
    file.seek(SeekFrom::Start(0)).map_err(map_io)?;
    let mut bytes = Vec::new();
    reserve_read_bytes(&mut bytes, before.size as usize)?;
    let mut scratch = [0; 8192];
    loop {
        let remaining = limit - bytes.len();
        let amount = remaining.clamp(1, scratch.len());
        let count = file.read(&mut scratch[..amount]).map_err(map_io)?;
        if count == 0 {
            break;
        }
        if remaining == 0 {
            return Err(FileSystemError::TooLarge);
        }
        reserve_read_bytes(&mut bytes, count)?;
        bytes.extend_from_slice(&scratch[..count]);
    }
    if stamp(file)? != before || bytes.len() as u64 != before.size {
        return Err(FileSystemError::Conflict);
    }
    Ok(Snapshot {
        stamp: before,
        bytes,
    })
}

fn observe(
    fs: &WindowsFileSystem,
    path: &Path,
    limit: usize,
) -> Result<(File, Snapshot), FileSystemError> {
    let mut file = open_read(path)?;
    let snapshot = read_file(&mut file, fs.root.volume(), limit)?;
    Ok((file, snapshot))
}

// Sharing excludes writes/deletion for the entire operation, so these retained
// handles establish unchanged preexisting evidence without copying its contents.
fn pin_existing(fs: &WindowsFileSystem) -> Result<Vec<(File, FileStamp)>, FileSystemError> {
    let mut pinned = Vec::new();
    for (index, entry) in std::fs::read_dir(fs.root.root())
        .map_err(map_io)?
        .enumerate()
    {
        if index >= 8192 {
            return Err(FileSystemError::TooLarge);
        }
        let entry = entry.map_err(map_io)?;
        let name = entry.file_name();
        let Some(name) = name.to_str().and_then(ManagedName::parse) else {
            continue;
        };
        if !name.is_backup() && name.role() != Role::Quarantine {
            continue;
        }
        if pinned.len() >= 1024 {
            return Err(FileSystemError::TooLarge);
        }
        let file = open_read(&fs.path(&name))?;
        let observed = stamp(&file)?;
        if observed.volume != fs.root.volume()
            || observed.links != 1
            || observed.attributes & 0x10 != 0
        {
            return Err(FileSystemError::Unsupported);
        }
        pinned
            .try_reserve(1)
            .map_err(|_| FileSystemError::Unavailable)?;
        pinned.push((file, observed));
    }
    Ok(pinned)
}

fn entry(fs: &WindowsFileSystem, path: &Path, expected: &Snapshot) -> EntryObservation {
    match observe(fs, path, expected.bytes.len()) {
        Ok((file, actual)) => {
            drop(file);
            if actual == *expected {
                EntryObservation::Expected(EXACT)
            } else {
                EntryObservation::Other
            }
        }
        Err(FileSystemError::NotFound) => EntryObservation::Absent,
        Err(FileSystemError::TooLarge | FileSystemError::Conflict) => EntryObservation::Other,
        Err(_) => EntryObservation::Unavailable,
    }
}

fn receipt(
    fs: &mut WindowsFileSystem,
    temporary: &Snapshot,
    backup: Option<FileToken>,
) -> ConfigCommitOutcome<FileToken, RevisionToken> {
    fs.current_epoch += 1;
    let current = fs.path(&ManagedName::Current);
    let flush = (|| {
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .share_mode(1)
            .custom_flags(0x0020_0000)
            .open(&current)
            .map_err(map_io)?;
        let actual = read_file(&mut file, fs.root.volume(), temporary.bytes.len())?;
        if !same_object(&actual.stamp, &temporary.stamp) || actual.bytes != temporary.bytes {
            return Err(FileSystemError::Conflict);
        }
        file.sync_all().map_err(map_io)
    })();
    let durability = match flush {
        Ok(()) => CommitDurability::Confirmed,
        Err(error) => CommitDurability::Unconfirmed(error),
    };
    let fresh = observe(fs, &current, temporary.bytes.len())
        .ok()
        .map(|(_, snapshot)| snapshot)
        .filter(|actual| {
            same_object(&actual.stamp, &temporary.stamp) && actual.bytes == temporary.bytes
        });
    let replaceable = fresh.is_some();
    let actual = fresh.unwrap_or_else(|| Snapshot {
        stamp: temporary.stamp.clone(),
        bytes: temporary.bytes.clone(),
    });
    ConfigCommitOutcome::Committed(ConfigCommitReceipt {
        revision: RevisionToken {
            nonce: fs.nonce,
            role: Role::Current,
            stamp: actual.stamp,
            bytes: actual.bytes,
            replaceable,
            current_epoch: fs.current_epoch,
        },
        backup,
        durability,
    })
}

pub(crate) fn commit(
    fs: &mut WindowsFileSystem,
    writer: &WriterToken,
    temporary: &mut TemporaryToken,
    mode: ConfigCommit<RevisionToken>,
) -> ConfigCommitOutcome<FileToken, RevisionToken> {
    commit_with(fs, writer, temporary, mode, &NativePublisher)
}

trait Publisher {
    fn move_new(&self, temporary: &std::path::Path, current: &std::path::Path) -> Result<(), u32>;
    fn replace(&self, temporary: &std::path::Path, current: &std::path::Path) -> Result<(), u32>;
}

fn commit_with(
    fs: &mut WindowsFileSystem,
    writer: &WriterToken,
    temporary: &mut TemporaryToken,
    mode: ConfigCommit<RevisionToken>,
    publisher: &impl Publisher,
) -> ConfigCommitOutcome<FileToken, RevisionToken> {
    use ConfigCommitOutcome::{Indeterminate, NotCommitted};
    if let Err(error) = fs.check_temporary(writer, temporary) {
        return NotCommitted(error);
    }
    if temporary.name.role() != Role::Temporary
        || temporary.lifecycle.state() != TemporaryState::Synced
        || temporary.stamp.is_none()
    {
        return NotCommitted(FileSystemError::InvalidToken);
    }
    if fs.current_epoch == u64::MAX {
        return NotCommitted(FileSystemError::Unavailable);
    }
    let (kind, revision, backup_name) = match mode {
        ConfigCommit::CreateNew => (PublicationKind::CreateNew, None, None),
        ConfigCommit::Replace {
            expected_revision,
            backup_id,
        } => {
            if fs.check_revision(&expected_revision).is_err()
                || expected_revision.role != Role::Current
                || !expected_revision.replaceable
                || expected_revision.current_epoch != fs.current_epoch
            {
                return NotCommitted(FileSystemError::Conflict);
            }
            (
                PublicationKind::Replace,
                Some(expected_revision),
                Some(ManagedName::Backup(backup_id)),
            )
        }
    };
    temporary.file = None;
    let temp_path = fs.path(&temporary.name);
    let current_path = fs.path(&ManagedName::Current);
    let expected = Snapshot {
        stamp: temporary.stamp.clone().unwrap(),
        bytes: temporary.expected.clone(),
    };
    match observe(fs, &temp_path, expected.bytes.len()) {
        Ok((file, actual)) => {
            drop(file);
            if actual != expected {
                return NotCommitted(FileSystemError::Conflict);
            }
        }
        Err(FileSystemError::TooLarge | FileSystemError::NotFound | FileSystemError::Conflict) => {
            return NotCommitted(FileSystemError::Conflict);
        }
        Err(error) => return NotCommitted(error),
    }
    let before = match observe(fs, &current_path, DOCUMENT_LIMIT) {
        Ok(value) => Some(value),
        Err(FileSystemError::NotFound) if kind == PublicationKind::CreateNew => None,
        Err(FileSystemError::NotFound) => return NotCommitted(FileSystemError::Conflict),
        Err(error) => return NotCommitted(error),
    };
    if let Some(revision) = &revision
        && !before.as_ref().is_some_and(|(_, snapshot)| {
            snapshot.stamp == revision.stamp && snapshot.bytes == revision.bytes
        })
    {
        return NotCommitted(FileSystemError::Conflict);
    }
    let pinned = match pin_existing(fs) {
        Ok(value) => value,
        Err(error) => return NotCommitted(error),
    };
    let backup = if let Some(name) = backup_name {
        let prepare = (|| {
            let mut file = OpenOptions::new()
                .read(true)
                .write(true)
                .create_new(true)
                .share_mode(0)
                .custom_flags(0x0020_0000)
                .open(fs.path(&name))
                .map_err(io_error)?;
            let previous = &before.as_ref().unwrap().1;
            file.write_all(&previous.bytes).map_err(map_io)?;
            file.sync_all().map_err(map_io)?;
            let actual = read_file(&mut file, fs.root.volume(), previous.bytes.len())?;
            if actual.bytes != previous.bytes {
                return Err(FileSystemError::Conflict);
            }
            let token = FileToken {
                nonce: fs.nonce,
                name,
                identity: Some(actual.stamp),
            };
            Ok((file, token))
        })();
        match prepare {
            Ok(value) => Some(value),
            Err(error) => return NotCommitted(error),
        }
    } else {
        None
    };
    // Close the current read handle before ReplaceFileW, then validate again.
    let before = before.map(|(file, snapshot)| {
        drop(file);
        snapshot
    });
    if let Some(previous) = &before
        && entry(fs, &current_path, previous) != EntryObservation::Expected(EXACT)
    {
        return NotCommitted(FileSystemError::Conflict);
    }
    if entry(fs, &temp_path, &expected) != EntryObservation::Expected(EXACT) {
        return NotCommitted(FileSystemError::Conflict);
    }
    let mut gate = PublicationGate::new();
    let attempt = match temporary.lifecycle.begin_publication(&mut gate, kind) {
        Ok(attempt) => attempt,
        Err(_) => return NotCommitted(FileSystemError::InvalidToken),
    };
    // Persist admission on the adapter too: an unwind must not reopen mutation.
    fs.reconciliation_required = true;
    let result = match kind {
        PublicationKind::CreateNew => publisher.move_new(&temp_path, &current_path),
        PublicationKind::Replace => publisher.replace(&temp_path, &current_path),
        PublicationKind::Quarantine => unreachable!(),
    };
    let current = observe(fs, &current_path, DOCUMENT_LIMIT);
    let destination_unchanged = match (&before, &current) {
        (Some(previous), Ok((_, actual))) if previous == actual => Verification::Verified,
        (None, Err(FileSystemError::NotFound)) => Verification::Verified,
        _ => Verification::Unknown,
    };
    let current_observation = match &current {
        Ok((_, actual)) if before.as_ref() == Some(actual) => CurrentObservation::Previous(EXACT),
        Ok((_, actual))
            if same_object(&actual.stamp, &expected.stamp) && actual.bytes == expected.bytes =>
        {
            CurrentObservation::New(EXACT)
        }
        Ok(_) => CurrentObservation::Other,
        Err(FileSystemError::NotFound) => CurrentObservation::Absent,
        Err(_) => CurrentObservation::Unavailable,
    };
    // Receipt reopen needs write access; do not retain the observation handle.
    drop(current);
    let evidence = NamespaceEvidence {
        current: current_observation,
        temporary: entry(fs, &temp_path, &expected),
        backup: match &backup {
            Some((file, token)) if stamp(file).ok().as_ref() == token.identity.as_ref() => {
                EntryObservation::Expected(EXACT)
            }
            Some(_) => EntryObservation::Unavailable,
            None => EntryObservation::Absent,
        },
        quarantine: EntryObservation::Absent,
        existing_entries_unchanged: if pinned
            .iter()
            .all(|(file, original)| stamp(file).as_ref() == Ok(original))
        {
            Verification::Verified
        } else {
            Verification::Unknown
        },
        destination_unchanged,
        no_adapter_mutation: Verification::Unknown,
    };
    let call = match result {
        Ok(()) => CallOutcome::Succeeded,
        Err(code) => CallOutcome::Failed(code),
    };
    let decision = attempt.finish(call, evidence);
    fs.reconciliation_required = gate.requires_reconciliation();
    let error = result
        .err()
        .map(|code| io_error(std::io::Error::from_raw_os_error(code as i32)))
        .unwrap_or(FileSystemError::Unavailable);
    match decision {
        PublicationDecision::Committed => receipt(fs, &expected, backup.map(|(_, token)| token)),
        PublicationDecision::NotCommitted => NotCommitted(error),
        PublicationDecision::Indeterminate => Indeterminate(error),
    }
}

#[cfg(test)]
mod tests {
    use super::super::{ManagedName, Role, test_root::TestRoot};
    use super::*;
    use crate::config_filesystem::stamp;
    use crate::config_publication::{TemporaryLifecycle, TemporaryState};
    use drape_core::domain::Guid;
    use drape_core::ports::CommitDurability;
    use std::fs::{self, OpenOptions};
    use std::os::windows::fs::OpenOptionsExt;
    use std::path::Path;

    fn id(n: u8) -> Guid {
        Guid::parse(&format!("00000000-0000-0000-0000-{n:012x}")).unwrap()
    }

    fn fixture(tag: &str) -> (TestRoot, WindowsFileSystem, WriterToken) {
        let root = TestRoot::new(tag);
        let mut fs = WindowsFileSystem::open(&root.0).unwrap();
        fs.active_writer = Some(1);
        let writer = WriterToken {
            nonce: fs.nonce,
            generation: 1,
            lock: OpenOptions::new()
                .read(true)
                .write(true)
                .create_new(true)
                .share_mode(0)
                .open(fs.path(&ManagedName::Lock))
                .unwrap(),
        };
        (root, fs, writer)
    }

    fn temporary(fs: &WindowsFileSystem, n: u8) -> TemporaryToken {
        let name = ManagedName::Temporary(id(n));
        fs::write(fs.path(&name), b"new\0bytes\r\n").unwrap();
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .share_mode(0)
            .open(fs.path(&name))
            .unwrap();
        file.sync_all().unwrap();
        let mut lifecycle = TemporaryLifecycle::new();
        lifecycle.begin_write().unwrap().finish(true);
        lifecycle.begin_sync().unwrap().finish(true);
        TemporaryToken {
            nonce: fs.nonce,
            writer_generation: 1,
            name,
            stamp: Some(stamp(&file).unwrap()),
            file: Some(file),
            expected: b"new\0bytes\r\n".to_vec(),
            lifecycle,
        }
    }

    fn previous(fs: &WindowsFileSystem) -> RevisionToken {
        fs::write(fs.path(&ManagedName::Current), b"old\0bytes\r\n ").unwrap();
        let file = std::fs::File::open(fs.path(&ManagedName::Current)).unwrap();
        RevisionToken {
            nonce: fs.nonce,
            role: Role::Current,
            stamp: stamp(&file).unwrap(),
            bytes: b"old\0bytes\r\n ".to_vec(),
            replaceable: true,
            current_epoch: fs.current_epoch,
        }
    }

    fn replacement(revision: RevisionToken) -> ConfigCommit<RevisionToken> {
        ConfigCommit::Replace {
            expected_revision: revision,
            backup_id: id(9),
        }
    }

    #[test]
    fn create_new_publishes_and_never_overwrites_existing_config() {
        let (_root, mut fs, writer) = fixture("publish-new");
        let mut temp = temporary(&fs, 1);
        let ConfigCommitOutcome::Committed(receipt) =
            commit(&mut fs, &writer, &mut temp, ConfigCommit::CreateNew)
        else {
            panic!("create must publish")
        };
        assert_eq!(receipt.revision.bytes, temp.expected);
        assert!(receipt.revision.replaceable);
        assert_eq!(receipt.revision.current_epoch, 1);
        assert_eq!(receipt.durability, CommitDurability::Confirmed);
        assert!(receipt.backup.is_none());
        assert!(temp.file.is_none());
        let mut collision = temporary(&fs, 2);
        assert_eq!(
            commit(&mut fs, &writer, &mut collision, ConfigCommit::CreateNew),
            ConfigCommitOutcome::NotCommitted(FileSystemError::AlreadyExists)
        );
        assert_eq!(
            fs::read(fs.path(&ManagedName::Current)).unwrap(),
            temp.expected
        );
        assert_eq!(
            fs::read(fs.path(&collision.name)).unwrap(),
            collision.expected
        );
        assert!(!fs.reconciliation_required);
    }

    #[test]
    fn replace_preserves_exact_previous_bytes_in_exclusive_backup() {
        let (_root, mut fs, writer) = fixture("publish-replace");
        let revision = previous(&fs);
        let mut temp = temporary(&fs, 1);
        let ConfigCommitOutcome::Committed(receipt) =
            commit(&mut fs, &writer, &mut temp, replacement(revision.clone()))
        else {
            panic!("replace must publish")
        };
        let backup = receipt.backup.unwrap();
        assert_eq!(fs::read(fs.path(&backup.name)).unwrap(), revision.bytes);
        assert!(backup.identity.is_some());
        assert_eq!(
            fs::read(fs.path(&ManagedName::Current)).unwrap(),
            temp.expected
        );
        assert!(receipt.revision.replaceable);
        assert_eq!(receipt.revision.current_epoch, 1);
        assert_eq!(receipt.durability, CommitDurability::Confirmed);
    }

    #[test]
    fn replace_with_stale_revision_is_conflict_and_changes_nothing() {
        let (_root, mut fs, writer) = fixture("publish-stale");
        let revision = previous(&fs);
        fs.current_epoch += 1;
        let mut temp = temporary(&fs, 1);
        assert_eq!(
            commit(&mut fs, &writer, &mut temp, replacement(revision.clone())),
            ConfigCommitOutcome::NotCommitted(FileSystemError::Conflict)
        );
        assert_eq!(
            fs::read(fs.path(&ManagedName::Current)).unwrap(),
            revision.bytes
        );
        assert!(!fs.path(&ManagedName::Backup(id(9))).exists());
    }

    #[test]
    fn backup_collision_aborts_before_publication() {
        let (_root, mut fs, writer) = fixture("publish-backup-collision");
        let revision = previous(&fs);
        fs::write(fs.path(&ManagedName::Backup(id(9))), b"existing backup").unwrap();
        let mut temp = temporary(&fs, 1);
        assert_eq!(
            commit(&mut fs, &writer, &mut temp, replacement(revision.clone())),
            ConfigCommitOutcome::NotCommitted(FileSystemError::AlreadyExists)
        );
        assert_eq!(
            fs::read(fs.path(&ManagedName::Backup(id(9)))).unwrap(),
            b"existing backup"
        );
        assert_eq!(
            fs::read(fs.path(&ManagedName::Current)).unwrap(),
            revision.bytes
        );
        assert_eq!(temp.lifecycle.state(), TemporaryState::Synced);
    }

    struct Failure(u32);
    impl Publisher for Failure {
        fn move_new(&self, _: &Path, _: &Path) -> Result<(), u32> {
            Err(self.0)
        }
        fn replace(&self, _: &Path, _: &Path) -> Result<(), u32> {
            Err(self.0)
        }
    }

    #[test]
    fn commit_failure_matrix_preserves_evidence() {
        for code in [1175, 1176, 1177, 5] {
            let (_root, mut fs, writer) = fixture("publish-matrix");
            let revision = previous(&fs);
            let mut temp = temporary(&fs, 1);
            let outcome = commit_with(
                &mut fs,
                &writer,
                &mut temp,
                replacement(revision.clone()),
                &Failure(code),
            );
            if matches!(code, 1176 | 1177) {
                assert!(matches!(outcome, ConfigCommitOutcome::Indeterminate(_)));
                assert!(fs.reconciliation_required);
                assert_eq!(temp.lifecycle.state(), TemporaryState::Indeterminate);
            } else {
                assert!(matches!(outcome, ConfigCommitOutcome::NotCommitted(_)));
                assert!(!fs.reconciliation_required);
                assert_eq!(temp.lifecycle.state(), TemporaryState::Consumed);
            }
            assert_eq!(
                fs::read(fs.path(&ManagedName::Backup(id(9)))).unwrap(),
                revision.bytes
            );
            assert_eq!(
                fs::read(fs.path(&ManagedName::Current)).unwrap(),
                revision.bytes
            );
            assert_eq!(fs::read(fs.path(&temp.name)).unwrap(), temp.expected);
        }
    }

    #[test]
    fn unsynced_or_replayed_temporary_is_not_committed() {
        let (_root, mut fs, writer) = fixture("publish-state");
        let mut temp = temporary(&fs, 1);
        temp.lifecycle = TemporaryLifecycle::new();
        assert_eq!(
            commit(&mut fs, &writer, &mut temp, ConfigCommit::CreateNew),
            ConfigCommitOutcome::NotCommitted(FileSystemError::InvalidToken)
        );
        temp.lifecycle.begin_write().unwrap().finish(true);
        temp.lifecycle.begin_sync().unwrap().finish(true);
        assert!(matches!(
            commit(&mut fs, &writer, &mut temp, ConfigCommit::CreateNew),
            ConfigCommitOutcome::Committed(_)
        ));
        assert_eq!(
            commit(&mut fs, &writer, &mut temp, ConfigCommit::CreateNew),
            ConfigCommitOutcome::NotCommitted(FileSystemError::InvalidToken)
        );
    }
}
