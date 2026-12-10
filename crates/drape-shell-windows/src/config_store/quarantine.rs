//! Quarantine of the current config and backup removal (spec "Publication and quarantine", "Durability, cleanup").

use super::{FileToken, ManagedName, RevisionToken, Role, WindowsFileSystem, WriterToken};
use crate::config_filesystem::{FileStamp, map_io, map_native, stamp};
use crate::config_publication::{
    CallOutcome, CurrentObservation, EntryObservation, ExactMatch, NamespaceEvidence,
    PublicationDecision, PublicationKind, Verification, classify,
};
use drape_core::domain::Guid;
use drape_core::ports::{FileSystemError, QuarantineOutcome};
use std::fs::{File, OpenOptions};
use std::io::{ErrorKind, Read};
use std::mem::{offset_of, size_of};
use std::os::windows::{ffi::OsStrExt, fs::OpenOptionsExt, io::AsRawHandle};
use std::path::Path;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Storage::FileSystem::{
    FILE_DISPOSITION_INFO, FILE_RENAME_INFO, FileDispositionInfo, FileRenameInfo,
    SetFileInformationByHandle,
};

const READ_DELETE: u32 = 0x8000_0000 | 0x0001_0000; // GENERIC_READ | DELETE
const NOFOLLOW: u32 = 0x0020_0000 | 0x0200_0000; // OPEN_REPARSE_POINT | BACKUP_SEMANTICS

trait Rename {
    fn rename(&self, file: &File, target: &Path) -> Result<(), FileSystemError>;
}

struct NativeRename;

impl Rename for NativeRename {
    fn rename(&self, file: &File, target: &Path) -> Result<(), FileSystemError> {
        let name: Vec<u16> = target.as_os_str().encode_wide().collect();
        let name_bytes = name
            .len()
            .checked_mul(size_of::<u16>())
            .ok_or(FileSystemError::TooLarge)?;
        let length = offset_of!(FILE_RENAME_INFO, FileName)
            .checked_add(name_bytes)
            .ok_or(FileSystemError::TooLarge)?
            .max(size_of::<FILE_RENAME_INFO>());
        let native_length = u32::try_from(length).map_err(|_| FileSystemError::TooLarge)?;
        let name_length = u32::try_from(name_bytes).map_err(|_| FileSystemError::TooLarge)?;
        let count = length.div_ceil(size_of::<FILE_RENAME_INFO>());
        let mut buffer = Vec::<FILE_RENAME_INFO>::new();
        buffer
            .try_reserve_exact(count)
            .map_err(|_| FileSystemError::Unavailable)?;
        buffer.resize_with(count, FILE_RENAME_INFO::default);
        buffer[0].FileNameLength = name_length;
        // SAFETY: FILE_RENAME_INFO elements give the allocation native alignment.
        // The zeroed header has ReplaceIfExists=FALSE and RootDirectory=NULL;
        // FileNameLength counts UTF-16 bytes, without a terminator. FileName starts
        // at the binding's field offset; the allocation covers its variable tail.
        // Copy targets allocated storage (not the one-element Rust field slice).
        // file owns the live handle; both buffers outlive the synchronous call.
        // The API borrows the handle and buffers and installs no callbacks.
        unsafe {
            let destination = buffer
                .as_mut_ptr()
                .cast::<u8>()
                .add(offset_of!(FILE_RENAME_INFO, FileName))
                .cast::<u16>();
            std::ptr::copy_nonoverlapping(name.as_ptr(), destination, name.len());
            SetFileInformationByHandle(
                HANDLE(file.as_raw_handle()),
                FileRenameInfo,
                buffer.as_ptr().cast(),
                native_length,
            )
            .map_err(map_native)
        }
    }
}

fn open_mutation(path: &Path, sharing: u32) -> Result<File, FileSystemError> {
    OpenOptions::new()
        .access_mode(READ_DELETE)
        .share_mode(sharing)
        .custom_flags(NOFOLLOW)
        .open(path)
        .map_err(map_io)
}

fn same_object(left: &FileStamp, right: &FileStamp) -> bool {
    left.volume == right.volume && left.identity == right.identity && left.created == right.created
}

fn verify_revision(
    file: &File,
    fs: &WindowsFileSystem,
    revision: &RevisionToken,
) -> Result<(), FileSystemError> {
    let before = stamp(file)?;
    if before.volume != fs.root.volume() || before.links != 1 || before.attributes & 0x10 != 0 {
        return Err(FileSystemError::Unsupported);
    }
    if before != revision.stamp || before.size != revision.bytes.len() as u64 {
        return Err(FileSystemError::Conflict);
    }
    let mut reader = file;
    let mut scratch = [0u8; 8192];
    for expected in revision.bytes.chunks(scratch.len()) {
        reader
            .read_exact(&mut scratch[..expected.len()])
            .map_err(|error| {
                if error.kind() == ErrorKind::UnexpectedEof {
                    FileSystemError::Conflict
                } else {
                    map_io(error)
                }
            })?;
        if &scratch[..expected.len()] != expected {
            return Err(FileSystemError::Conflict);
        }
    }
    if reader.read(&mut scratch[..1]).map_err(map_io)? != 0 || stamp(file)? != before {
        return Err(FileSystemError::Conflict);
    }
    Ok(())
}

fn observe(
    fs: &WindowsFileSystem,
    name: &ManagedName,
    revision: &RevisionToken,
) -> EntryObservation {
    // Share DELETE so this read is compatible with our retained rename handle.
    // That handle continues to exclude other writers/deleters of the source.
    let observed = OpenOptions::new()
        .read(true)
        .share_mode(1 | 4)
        .custom_flags(NOFOLLOW)
        .open(fs.path(name))
        .map_err(map_io)
        .and_then(|file| verify_revision(&file, fs, revision));
    match observed {
        Ok(()) => EntryObservation::Expected(ExactMatch {
            identity: Verification::Verified,
            bytes: Verification::Verified,
        }),
        Err(FileSystemError::NotFound) => EntryObservation::Absent,
        Err(FileSystemError::Conflict) => EntryObservation::Other,
        Err(_) => EntryObservation::Unavailable,
    }
}

pub(crate) fn quarantine_current(
    fs: &mut WindowsFileSystem,
    writer: &WriterToken,
    expected_revision: &RevisionToken,
    quarantine_id: Guid,
) -> QuarantineOutcome<FileToken> {
    quarantine_with(fs, writer, expected_revision, quarantine_id, &NativeRename)
}

fn quarantine_with(
    fs: &mut WindowsFileSystem,
    writer: &WriterToken,
    revision: &RevisionToken,
    id: Guid,
    rename: &impl Rename,
) -> QuarantineOutcome<FileToken> {
    let prepare = || {
        fs.check_writer(writer)?;
        fs.check_revision(revision)?;
        if revision.role != Role::Current || !revision.replaceable {
            return Err(FileSystemError::InvalidToken);
        }
        if revision.current_epoch != fs.current_epoch {
            return Err(FileSystemError::Conflict);
        }
        let next_epoch = fs
            .current_epoch
            .checked_add(1)
            .ok_or(FileSystemError::Unavailable)?;
        let source = open_mutation(&fs.path(&ManagedName::Current), 1)?;
        verify_revision(&source, fs, revision)?;
        let target = fs.path(&ManagedName::Quarantine(id));
        match std::fs::symlink_metadata(&target) {
            Ok(_) => return Err(FileSystemError::AlreadyExists),
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(map_io(error)),
        }
        Ok((source, target, next_epoch))
    };
    let (source, target, next_epoch) = match prepare() {
        Ok(prepared) => prepared,
        Err(error) => return QuarantineOutcome::NotMoved(error),
    };
    fs.reconciliation_required = true;
    let result = rename.rename(&source, &target);
    let decision = match result {
        Ok(()) => PublicationDecision::Committed,
        Err(_) => {
            let current = match observe(fs, &ManagedName::Current, revision) {
                EntryObservation::Expected(exact) => CurrentObservation::Previous(exact),
                EntryObservation::Absent => CurrentObservation::Absent,
                EntryObservation::Other => CurrentObservation::Other,
                _ => CurrentObservation::Unavailable,
            };
            let quarantine = observe(fs, &ManagedName::Quarantine(id), revision);
            classify(
                PublicationKind::Quarantine,
                CallOutcome::CompletionUnknown,
                NamespaceEvidence {
                    current,
                    quarantine,
                    temporary: EntryObservation::Unavailable,
                    backup: EntryObservation::Unavailable,
                    // The sole mutation targets the retained source, with overwrite
                    // disabled. No preexisting backup/quarantine object is modified.
                    existing_entries_unchanged: Verification::Verified,
                    destination_unchanged: if quarantine == EntryObservation::Absent {
                        Verification::Verified
                    } else {
                        Verification::Unknown
                    },
                    no_adapter_mutation: Verification::Unknown,
                },
            )
        }
    };
    fs.reconciliation_required = decision == PublicationDecision::Indeterminate;
    match decision {
        PublicationDecision::Committed => {
            fs.current_epoch = next_epoch;
            QuarantineOutcome::Moved(FileToken {
                nonce: fs.nonce,
                name: ManagedName::Quarantine(id),
                identity: Some(revision.stamp.clone()),
            })
        }
        PublicationDecision::NotCommitted => {
            QuarantineOutcome::NotMoved(result.err().unwrap_or(FileSystemError::Unavailable))
        }
        PublicationDecision::Indeterminate => {
            QuarantineOutcome::Indeterminate(result.err().unwrap_or(FileSystemError::Unavailable))
        }
    }
}

pub(crate) fn remove_backup(
    fs: &mut WindowsFileSystem,
    writer: &WriterToken,
    backup: &FileToken,
    expected_revision: &RevisionToken,
) -> Result<(), FileSystemError> {
    fs.check_writer(writer)?;
    fs.check_file(backup)?;
    fs.check_revision(expected_revision)?;
    if !backup.name.is_backup()
        || backup.name.role() != expected_revision.role
        || ManagedName::parse(&backup.name.basename()).as_ref() != Some(&backup.name)
    {
        return Err(FileSystemError::InvalidToken);
    }
    let identity = backup
        .identity
        .as_ref()
        .ok_or(FileSystemError::InvalidToken)?;
    let file = open_mutation(&fs.path(&backup.name), 0)?;
    if !same_object(&stamp(&file)?, identity) {
        return Err(FileSystemError::InvalidToken);
    }
    verify_revision(&file, fs, expected_revision)?;
    let disposition = FILE_DISPOSITION_INFO { DeleteFile: true };
    // SAFETY: file owns the exclusive live handle with DELETE access. disposition
    // has the binding's layout and remains alive for the synchronous borrowed
    // call. File's RAII closes the handle, completing deletion; no callback or
    // ownership transfer occurs and no path is reopened for deletion.
    unsafe {
        SetFileInformationByHandle(
            HANDLE(file.as_raw_handle()),
            FileDispositionInfo,
            (&disposition as *const FILE_DISPOSITION_INFO).cast(),
            size_of::<FILE_DISPOSITION_INFO>() as u32,
        )
        .map_err(map_native)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config_filesystem::stamp;
    use crate::config_store::{ManagedName, test_root::TestRoot};
    use std::fs::{self, File, OpenOptions};
    use std::os::windows::fs::OpenOptionsExt;

    fn id() -> Guid {
        Guid::parse("0123abcd-4567-89ef-0123-456789abcdef").unwrap()
    }

    fn fixture(tag: &str) -> (TestRoot, WindowsFileSystem, WriterToken) {
        let root = TestRoot::new(tag);
        let mut fs = WindowsFileSystem::open(&root.0).unwrap();
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .share_mode(0)
            .open(fs.path(&ManagedName::Lock))
            .unwrap();
        fs.active_writer = Some(1);
        let writer = WriterToken {
            nonce: fs.nonce,
            generation: 1,
            lock,
        };
        (root, fs, writer)
    }

    fn revision(fs: &WindowsFileSystem, name: &ManagedName) -> RevisionToken {
        RevisionToken {
            nonce: fs.nonce,
            role: name.role(),
            stamp: stamp(&File::open(fs.path(name)).unwrap()).unwrap(),
            bytes: fs::read(fs.path(name)).unwrap(),
            replaceable: true,
            current_epoch: fs.current_epoch,
        }
    }

    fn token(fs: &WindowsFileSystem, name: ManagedName, revision: &RevisionToken) -> FileToken {
        FileToken {
            nonce: fs.nonce,
            name,
            identity: Some(revision.stamp.clone()),
        }
    }

    #[test]
    fn quarantine_moves_exact_bytes_and_leaves_current_absent() {
        let (_root, mut fs, writer) = fixture("quarantine-move");
        let bytes = b"corrupt\0\xff\n";
        fs::write(fs.path(&ManagedName::Current), bytes).unwrap();
        let revision = revision(&fs, &ManagedName::Current);
        let outcome = quarantine_current(&mut fs, &writer, &revision, id());
        let QuarantineOutcome::Moved(moved) = outcome else {
            panic!("{outcome:?}")
        };
        assert_eq!(moved.name, ManagedName::Quarantine(id()));
        assert_eq!(moved.nonce, fs.nonce);
        assert_eq!(
            moved.identity.as_ref().unwrap().identity,
            revision.stamp.identity
        );
        assert_eq!(fs::read(fs.path(&moved.name)).unwrap(), bytes);
        assert!(!fs.path(&ManagedName::Current).exists());
        assert_eq!(fs.current_epoch, 1);
        assert!(!fs.reconciliation_required);
    }

    #[test]
    fn quarantine_collision_is_not_moved_and_changes_nothing() {
        let (_root, mut fs, writer) = fixture("quarantine-collision");
        fs::write(fs.path(&ManagedName::Current), b"corrupt").unwrap();
        fs::write(fs.path(&ManagedName::Quarantine(id())), b"existing").unwrap();
        let revision = revision(&fs, &ManagedName::Current);
        assert_eq!(
            quarantine_current(&mut fs, &writer, &revision, id()),
            QuarantineOutcome::NotMoved(FileSystemError::AlreadyExists)
        );
        assert_eq!(
            fs::read(fs.path(&ManagedName::Current)).unwrap(),
            b"corrupt"
        );
        assert_eq!(
            fs::read(fs.path(&ManagedName::Quarantine(id()))).unwrap(),
            b"existing"
        );
        assert_eq!(fs.current_epoch, 0);
    }

    #[test]
    fn quarantine_with_stale_revision_is_not_moved() {
        let (_root, mut fs, writer) = fixture("quarantine-stale");
        fs::write(fs.path(&ManagedName::Current), b"old").unwrap();
        let revision = revision(&fs, &ManagedName::Current);
        fs::write(fs.path(&ManagedName::Current), b"new").unwrap();
        assert_eq!(
            quarantine_current(&mut fs, &writer, &revision, id()),
            QuarantineOutcome::NotMoved(FileSystemError::Conflict)
        );
        assert_eq!(fs::read(fs.path(&ManagedName::Current)).unwrap(), b"new");
        assert!(!fs.path(&ManagedName::Quarantine(id())).exists());
    }

    #[test]
    fn remove_backup_requires_matching_revision() {
        let (_root, mut fs, writer) = fixture("backup-revision");
        for name in [
            ManagedName::Backup(id()),
            ManagedName::LegacyBackup("config-20241209-120000.json".into()),
        ] {
            fs::write(fs.path(&name), b"saved").unwrap();
            let original = revision(&fs, &name);
            let backup = token(&fs, name.clone(), &original);
            let mut wrong = original.clone();
            wrong.bytes[0] ^= 1;
            assert_eq!(
                remove_backup(&mut fs, &writer, &backup, &wrong),
                Err(FileSystemError::Conflict)
            );
            assert_eq!(fs::read(fs.path(&name)).unwrap(), b"saved");
            remove_backup(&mut fs, &writer, &backup, &original).unwrap();
            assert!(!fs.path(&name).exists());
        }
    }

    #[test]
    fn remove_backup_rejects_current_and_quarantine_tokens() {
        let (_root, mut fs, writer) = fixture("backup-role");
        for name in [ManagedName::Current, ManagedName::Quarantine(id())] {
            fs::write(fs.path(&name), b"preserved").unwrap();
            let revision = revision(&fs, &name);
            let backup = token(&fs, name.clone(), &revision);
            assert_eq!(
                remove_backup(&mut fs, &writer, &backup, &revision),
                Err(FileSystemError::InvalidToken)
            );
            assert_eq!(fs::read(fs.path(&name)).unwrap(), b"preserved");
        }
    }

    #[test]
    fn quarantine_rename_errors_require_namespace_evidence_and_block_uncertainty() {
        struct FailedRename(u8);
        impl Rename for FailedRename {
            fn rename(&self, file: &File, target: &std::path::Path) -> Result<(), FileSystemError> {
                if self.0 != 0 {
                    NativeRename.rename(file, target).unwrap();
                }
                if self.0 == 2 {
                    fs::write(target.parent().unwrap().join("config.json"), b"unexpected").unwrap();
                }
                Err(FileSystemError::Unavailable)
            }
        }
        for mode in 0..3 {
            let (_root, mut fs, writer) = fixture("quarantine-outcome");
            fs::write(fs.path(&ManagedName::Current), b"corrupt").unwrap();
            let revision = revision(&fs, &ManagedName::Current);
            let outcome = quarantine_with(&mut fs, &writer, &revision, id(), &FailedRename(mode));
            match mode {
                0 => {
                    assert_eq!(
                        outcome,
                        QuarantineOutcome::NotMoved(FileSystemError::Unavailable)
                    );
                    assert_eq!(fs.current_epoch, 0);
                    assert!(!fs.reconciliation_required);
                    assert_eq!(
                        fs::read(fs.path(&ManagedName::Current)).unwrap(),
                        b"corrupt"
                    );
                }
                1 => {
                    assert!(matches!(outcome, QuarantineOutcome::Moved(_)));
                    assert_eq!(fs.current_epoch, 1);
                    assert!(!fs.reconciliation_required);
                    assert!(!fs.path(&ManagedName::Current).exists());
                }
                _ => {
                    assert_eq!(
                        outcome,
                        QuarantineOutcome::Indeterminate(FileSystemError::Unavailable)
                    );
                    assert!(fs.reconciliation_required);
                    assert!(matches!(
                        quarantine_current(&mut fs, &writer, &revision, id()),
                        QuarantineOutcome::NotMoved(_)
                    ));
                    assert_eq!(
                        fs::read(fs.path(&ManagedName::Current)).unwrap(),
                        b"unexpected"
                    );
                }
            }
            if mode != 0 {
                assert_eq!(
                    fs::read(fs.path(&ManagedName::Quarantine(id()))).unwrap(),
                    b"corrupt"
                );
            }
        }
    }
}
