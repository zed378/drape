//! Writer exclusion through `config.writer.lock` (spec "Confinement and exclusion").

use super::{ManagedName, WindowsFileSystem, WriterToken};
use crate::config_filesystem::{map_io, stamp};
use drape_core::ports::FileSystemError;
use std::fs::OpenOptions;
use std::os::windows::fs::OpenOptionsExt;
use windows::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT,
};

pub(crate) fn acquire(fs: &mut WindowsFileSystem) -> Result<WriterToken, FileSystemError> {
    if fs.reconciliation_required {
        return Err(FileSystemError::Unavailable);
    }
    if fs.active_writer.is_some() {
        return Err(FileSystemError::Conflict);
    }
    let generation = fs.next_generation;
    let next_generation = generation
        .checked_add(1)
        .ok_or(FileSystemError::Unavailable)?;
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
        .open(fs.path(&ManagedName::Lock))
        .map_err(map_io)?;
    let observed = stamp(&lock)?;
    if observed.volume != fs.root.volume()
        || observed.links != 1
        || observed.attributes & (FILE_ATTRIBUTE_DIRECTORY.0 | FILE_ATTRIBUTE_REPARSE_POINT.0) != 0
    {
        return Err(FileSystemError::Unsupported);
    }
    fs.next_generation = next_generation;
    fs.active_writer = Some(generation);
    Ok(WriterToken {
        nonce: fs.nonce,
        generation,
        lock,
    })
}

pub(crate) fn release(
    fs: &mut WindowsFileSystem,
    writer: WriterToken,
) -> Result<(), FileSystemError> {
    if writer.nonce != fs.nonce || fs.active_writer != Some(writer.generation) {
        return Err(FileSystemError::InvalidToken);
    }
    fs.active_writer = None;
    drop(writer);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config_store::test_root::TestRoot;

    fn duplicate(writer: &WriterToken) -> WriterToken {
        WriterToken {
            nonce: writer.nonce,
            generation: writer.generation,
            lock: writer.lock.try_clone().unwrap(),
        }
    }

    #[test]
    fn second_writer_in_same_adapter_is_conflict() {
        let root = TestRoot::new("writer-same");
        let mut fs = WindowsFileSystem::open(&root.0).unwrap();
        let writer = acquire(&mut fs).unwrap();
        assert_eq!(acquire(&mut fs).unwrap_err(), FileSystemError::Conflict);
        assert_eq!(fs.active_writer, Some(writer.generation));
        release(&mut fs, writer).unwrap();
        assert_eq!(fs.active_writer, None);
        let next = acquire(&mut fs).unwrap();
        assert_eq!(next.generation, 2);
        release(&mut fs, next).unwrap();
    }

    #[test]
    fn second_adapter_on_same_root_is_conflict_until_release() {
        let root = TestRoot::new("writer-adapters");
        let mut first = WindowsFileSystem::open(&root.0).unwrap();
        let mut second = WindowsFileSystem::open(&root.0).unwrap();
        let writer = acquire(&mut first).unwrap();
        assert_eq!(acquire(&mut second).unwrap_err(), FileSystemError::Conflict);
        assert_eq!(second.active_writer, None);
        assert_eq!(second.next_generation, 1);
        release(&mut first, writer).unwrap();
        let writer = acquire(&mut second).unwrap();
        assert_eq!(acquire(&mut first).unwrap_err(), FileSystemError::Conflict);
        release(&mut second, writer).unwrap();
    }

    #[test]
    fn foreign_or_released_writer_is_rejected() {
        let root = TestRoot::new("writer-tokens");
        let other_root = TestRoot::new("writer-foreign");
        let mut fs = WindowsFileSystem::open(&root.0).unwrap();
        let mut other = WindowsFileSystem::open(&other_root.0).unwrap();
        let writer = acquire(&mut fs).unwrap();
        let foreign = acquire(&mut other).unwrap();
        assert_eq!(
            release(&mut fs, duplicate(&foreign)),
            Err(FileSystemError::InvalidToken)
        );
        assert_eq!(fs.active_writer, Some(writer.generation));
        release(&mut other, foreign).unwrap();

        let replay = duplicate(&writer);
        let released_generation = writer.generation;
        release(&mut fs, writer).unwrap();
        assert_eq!(release(&mut fs, replay), Err(FileSystemError::InvalidToken));
        assert_eq!(fs.active_writer, None);

        let current = acquire(&mut fs).unwrap();
        let stale = WriterToken {
            generation: released_generation,
            ..duplicate(&current)
        };
        assert_eq!(release(&mut fs, stale), Err(FileSystemError::InvalidToken));
        assert_eq!(fs.active_writer, Some(current.generation));
        release(&mut fs, current).unwrap();
    }

    #[test]
    fn lock_file_is_never_truncated() {
        let root = TestRoot::new("writer-bytes");
        let path = root.0.join("config.writer.lock");
        let bytes = b"existing lock bytes\0\xff";
        std::fs::write(&path, bytes).unwrap();
        let mut fs = WindowsFileSystem::open(&root.0).unwrap();
        for _ in 0..2 {
            let writer = acquire(&mut fs).unwrap();
            release(&mut fs, writer).unwrap();
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
        }
    }

    #[test]
    fn reconciliation_blocks_acquisition_but_allows_release() {
        let root = TestRoot::new("writer-reconcile");
        let mut fs = WindowsFileSystem::open(&root.0).unwrap();
        fs.reconciliation_required = true;
        assert_eq!(acquire(&mut fs).unwrap_err(), FileSystemError::Unavailable);
        assert!(!root.0.join("config.writer.lock").exists());
        fs.reconciliation_required = false;
        let writer = acquire(&mut fs).unwrap();
        fs.reconciliation_required = true;
        assert_eq!(acquire(&mut fs).unwrap_err(), FileSystemError::Unavailable);
        release(&mut fs, writer).unwrap();
        let mut other = WindowsFileSystem::open(&root.0).unwrap();
        let writer = acquire(&mut other).unwrap();
        release(&mut other, writer).unwrap();
    }

    #[test]
    fn hardlinked_lock_is_rejected_without_changing_bytes() {
        let root = TestRoot::new("writer-hardlink");
        let path = root.0.join("config.writer.lock");
        let alias = root.0.join("alias");
        std::fs::write(&path, b"preserved").unwrap();
        std::fs::hard_link(&path, &alias).unwrap();
        let mut fs = WindowsFileSystem::open(&root.0).unwrap();
        assert_eq!(acquire(&mut fs).unwrap_err(), FileSystemError::Unsupported);
        assert_eq!(fs.active_writer, None);
        assert_eq!(fs.next_generation, 1);
        assert_eq!(std::fs::read(&alias).unwrap(), b"preserved");
    }
}
