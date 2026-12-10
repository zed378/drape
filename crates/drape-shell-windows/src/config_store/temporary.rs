//! Temporary output lifecycle (spec "Bounded observations and temporary output").

use super::{ManagedName, TemporaryToken, WindowsFileSystem, WriterToken};
use crate::config_filesystem::{map_io, map_native, reserve_read_bytes, stamp};
use crate::config_publication::{TemporaryLifecycle, TemporaryState};
use drape_core::domain::Guid;
use drape_core::ports::{Cancellation, FileSystemError, TemporaryCleanup};
use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Storage::FileSystem::{
    FILE_DISPOSITION_INFO, FileDispositionInfo, SetFileInformationByHandle,
};

const READ_WRITE_DELETE: u32 = 0xc001_0000;
const DELETE_AND_READ_ATTRIBUTES: u32 = 0x0001_0080;
const OPEN_REPARSE_POINT: u32 = 0x0020_0000;

pub(crate) fn create(
    fs: &mut WindowsFileSystem,
    writer: &WriterToken,
    temporary_id: Guid,
) -> Result<TemporaryToken, FileSystemError> {
    fs.check_writer(writer)?;
    let name = ManagedName::Temporary(temporary_id);
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        // DELETE access permits cleanup through the original exclusive handle.
        .access_mode(READ_WRITE_DELETE)
        .share_mode(0)
        .custom_flags(OPEN_REPARSE_POINT)
        .open(fs.path(&name))
        .map_err(|error| {
            if error.kind() == io::ErrorKind::AlreadyExists {
                FileSystemError::AlreadyExists
            } else {
                map_io(error)
            }
        })?;
    let observed = stamp(&file)?;
    if observed.volume != fs.root.volume() || observed.links != 1 {
        return Err(FileSystemError::Unsupported);
    }
    Ok(TemporaryToken {
        nonce: fs.nonce,
        writer_generation: writer.generation,
        name,
        file: Some(file),
        stamp: Some(observed),
        expected: Vec::new(),
        lifecycle: TemporaryLifecycle::new(),
    })
}

pub(crate) fn write(
    fs: &mut WindowsFileSystem,
    writer: &WriterToken,
    temporary: &mut TemporaryToken,
    bytes: &[u8],
    cancellation: &Cancellation,
) -> Result<(), FileSystemError> {
    fs.check_temporary(writer, temporary)?;
    let attempt = temporary
        .lifecycle
        .begin_write()
        .map_err(|_| FileSystemError::InvalidToken)?;
    let check = || {
        if cancellation.is_cancelled() {
            Err(FileSystemError::Cancelled)
        } else {
            Ok(())
        }
    };
    check()?;
    let file = temporary
        .file
        .as_mut()
        .ok_or(FileSystemError::InvalidToken)?;
    let mut expected = Vec::new();
    reserve_read_bytes(&mut expected, bytes.len())?;
    let mut remaining = bytes;
    while !remaining.is_empty() {
        check()?;
        // Bound each synchronous write so cancellation is observed between chunks.
        let count = match file.write(&remaining[..remaining.len().min(64 * 1024)]) {
            Ok(0) => return Err(FileSystemError::Unavailable),
            Ok(count) => count,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(map_io(error)),
        };
        remaining = &remaining[count..];
    }
    check()?;
    expected.extend_from_slice(bytes);
    temporary.expected = expected;
    attempt.finish(true);
    Ok(())
}

pub(crate) fn sync(
    fs: &mut WindowsFileSystem,
    writer: &WriterToken,
    temporary: &mut TemporaryToken,
    cancellation: &Cancellation,
) -> Result<(), FileSystemError> {
    fs.check_temporary(writer, temporary)?;
    let attempt = temporary
        .lifecycle
        .begin_sync()
        .map_err(|_| FileSystemError::InvalidToken)?;
    if cancellation.is_cancelled() {
        return Err(FileSystemError::Cancelled);
    }
    temporary
        .file
        .as_ref()
        .ok_or(FileSystemError::InvalidToken)?
        .sync_all()
        .map_err(map_io)?;
    if cancellation.is_cancelled() {
        return Err(FileSystemError::Cancelled);
    }
    attempt.finish(true);
    Ok(())
}

pub(crate) fn cleanup(
    fs: &mut WindowsFileSystem,
    writer: &WriterToken,
    temporary: &mut TemporaryToken,
) -> Result<TemporaryCleanup, FileSystemError> {
    fs.check_temporary(writer, temporary)?;
    if !matches!(temporary.name, ManagedName::Temporary(_)) {
        return Err(FileSystemError::InvalidToken);
    }
    if temporary.lifecycle.state() == TemporaryState::Indeterminate {
        return Err(FileSystemError::Unavailable);
    }
    let expected = temporary
        .stamp
        .as_ref()
        .ok_or(FileSystemError::InvalidToken)?;
    let reopened;
    let file = if let Some(file) = temporary.file.as_ref() {
        file
    } else {
        reopened = match OpenOptions::new()
            .access_mode(DELETE_AND_READ_ATTRIBUTES)
            .share_mode(0)
            .custom_flags(OPEN_REPARSE_POINT)
            .open(fs.path(&temporary.name))
        {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(TemporaryCleanup::AlreadyAbsent);
            }
            Err(error) => return Err(map_io(error)),
        };
        &reopened
    };
    let observed = stamp(file)?;
    if observed.volume != expected.volume || observed.identity != expected.identity {
        return Err(FileSystemError::InvalidToken);
    }
    delete_owned(file)?;
    drop(temporary.file.take());
    Ok(TemporaryCleanup::Removed)
}

fn delete_owned(file: &File) -> Result<(), FileSystemError> {
    let disposition = FILE_DISPOSITION_INFO {
        DeleteFile: true.into(),
    };
    // SAFETY: File owns this live exclusive DELETE-capable handle on the calling
    // worker. The initialized structure lives through the synchronous call;
    // Windows borrows the handle, and File alone closes it after success.
    unsafe {
        SetFileInformationByHandle(
            HANDLE(file.as_raw_handle()),
            FileDispositionInfo,
            (&raw const disposition).cast(),
            std::mem::size_of::<FILE_DISPOSITION_INFO>() as u32,
        )
    }
    .map_err(map_native)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config_filesystem::stamp;
    use crate::config_publication::{TemporaryLifecycle, TemporaryState};
    use crate::config_store::{ManagedName, test_root::TestRoot};
    use std::fs::{File, OpenOptions};
    use std::io::{Read, Seek, SeekFrom};
    use std::os::windows::fs::OpenOptionsExt;

    fn fixture(tag: &str) -> (TestRoot, WindowsFileSystem, WriterToken, TemporaryToken) {
        let root = TestRoot::new(tag);
        let mut fs = WindowsFileSystem::open(&root.0).unwrap();
        fs.active_writer = Some(7);
        let writer = WriterToken {
            nonce: fs.nonce,
            generation: 7,
            lock: File::create(root.0.join("fixture.lock")).unwrap(),
        };
        let name = ManagedName::Temporary(Guid::from_bytes([1; 16]).unwrap());
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .access_mode(0xc001_0000) // GENERIC_READ | GENERIC_WRITE | DELETE
            .share_mode(0)
            .open(fs.path(&name))
            .unwrap();
        let temporary = TemporaryToken {
            nonce: fs.nonce,
            writer_generation: writer.generation,
            name,
            stamp: Some(stamp(&file).unwrap()),
            file: Some(file),
            expected: Vec::new(),
            lifecycle: TemporaryLifecycle::new(),
        };
        (root, fs, writer, temporary)
    }

    #[test]
    fn create_is_exclusive_and_collision_is_already_exists() {
        let (_root, mut fs, writer, _fixture) = fixture("temp-create");
        let id = Guid::from_bytes([2; 16]).unwrap();
        let mut created = create(&mut fs, &writer, id).unwrap();
        assert_eq!(created.lifecycle.state(), TemporaryState::Empty);
        assert_eq!(stamp(created.file.as_ref().unwrap()).unwrap().size, 0);
        assert!(created.stamp.is_some());
        assert!(
            OpenOptions::new()
                .read(true)
                .open(fs.path(&created.name))
                .is_err()
        );
        assert!(matches!(
            create(&mut fs, &writer, id),
            Err(FileSystemError::AlreadyExists)
        ));
        write(
            &mut fs,
            &writer,
            &mut created,
            b"retained",
            &Cancellation::default(),
        )
        .unwrap();
        drop(created.file.take());
        assert!(matches!(
            create(&mut fs, &writer, id),
            Err(FileSystemError::AlreadyExists)
        ));
        assert_eq!(std::fs::read(fs.path(&created.name)).unwrap(), b"retained");
    }

    #[test]
    fn single_complete_write_then_sync_then_repeat_write_rejected() {
        let (_root, mut fs, writer, mut temporary) = fixture("temp-write");
        let cancellation = Cancellation::default();
        assert_eq!(
            sync(&mut fs, &writer, &mut temporary, &cancellation),
            Err(FileSystemError::InvalidToken)
        );
        write(
            &mut fs,
            &writer,
            &mut temporary,
            b"complete bytes",
            &cancellation,
        )
        .unwrap();
        assert_eq!(temporary.lifecycle.state(), TemporaryState::Written);
        assert_eq!(temporary.expected, b"complete bytes");
        sync(&mut fs, &writer, &mut temporary, &cancellation).unwrap();
        assert_eq!(temporary.lifecycle.state(), TemporaryState::Synced);
        let file = temporary.file.as_mut().unwrap();
        file.seek(SeekFrom::Start(0)).unwrap();
        let mut actual = Vec::new();
        file.read_to_end(&mut actual).unwrap();
        assert_eq!(actual, b"complete bytes");
        assert_eq!(
            write(&mut fs, &writer, &mut temporary, b"again", &cancellation),
            Err(FileSystemError::InvalidToken)
        );
        assert_eq!(temporary.lifecycle.state(), TemporaryState::Poisoned);
        assert_eq!(
            sync(&mut fs, &writer, &mut temporary, &cancellation),
            Err(FileSystemError::InvalidToken)
        );
    }

    #[test]
    fn cancelled_write_poisons_temporary() {
        let (_root, mut fs, writer, mut temporary) = fixture("temp-cancel");
        let cancellation = Cancellation::default();
        cancellation.cancel();
        assert_eq!(
            write(
                &mut fs,
                &writer,
                &mut temporary,
                b"cancelled",
                &cancellation
            ),
            Err(FileSystemError::Cancelled)
        );
        assert_eq!(temporary.lifecycle.state(), TemporaryState::Poisoned);
        assert_eq!(stamp(temporary.file.as_ref().unwrap()).unwrap().size, 0);
        assert!(temporary.expected.is_empty());
        assert_eq!(
            write(
                &mut fs,
                &writer,
                &mut temporary,
                b"retry",
                &Cancellation::default()
            ),
            Err(FileSystemError::InvalidToken)
        );
    }

    #[test]
    fn cleanup_removes_owned_temporary_and_is_idempotent() {
        for closed in [false, true] {
            let (_root, mut fs, writer, mut temporary) = fixture("temp-cleanup");
            if closed {
                drop(temporary.file.take());
            }
            let path = fs.path(&temporary.name);
            assert_eq!(
                cleanup(&mut fs, &writer, &mut temporary),
                Ok(TemporaryCleanup::Removed)
            );
            assert!(temporary.file.is_none());
            assert!(!path.exists());
            assert_eq!(
                cleanup(&mut fs, &writer, &mut temporary),
                Ok(TemporaryCleanup::AlreadyAbsent)
            );
        }
    }

    #[test]
    fn cleanup_never_deletes_foreign_replacement() {
        let (_root, mut fs, writer, mut temporary) = fixture("temp-foreign");
        let path = fs.path(&temporary.name);
        drop(temporary.file.take());
        std::fs::remove_file(&path).unwrap();
        std::fs::write(&path, b"foreign replacement").unwrap();
        assert_eq!(
            cleanup(&mut fs, &writer, &mut temporary),
            Err(FileSystemError::InvalidToken)
        );
        assert_eq!(std::fs::read(path).unwrap(), b"foreign replacement");
    }

    #[test]
    fn writer_mismatch_is_invalid_token() {
        let (_root, mut fs, mut writer, mut temporary) = fixture("temp-writer");
        writer.generation += 1;
        let cancellation = Cancellation::default();
        assert!(matches!(
            create(&mut fs, &writer, Guid::from_bytes([3; 16]).unwrap()),
            Err(FileSystemError::InvalidToken)
        ));
        assert_eq!(
            write(
                &mut fs,
                &writer,
                &mut temporary,
                b"wrong writer",
                &cancellation
            ),
            Err(FileSystemError::InvalidToken)
        );
        assert_eq!(
            sync(&mut fs, &writer, &mut temporary, &cancellation),
            Err(FileSystemError::InvalidToken)
        );
        assert_eq!(
            cleanup(&mut fs, &writer, &mut temporary),
            Err(FileSystemError::InvalidToken)
        );
        assert_eq!(temporary.lifecycle.state(), TemporaryState::Empty);
        assert_eq!(stamp(temporary.file.as_ref().unwrap()).unwrap().size, 0);
    }
}
