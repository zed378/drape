//! R1-02 Windows adapter for the Core `FileSystem` config port.
//!
//! Spec: MEMORY/specs/R1-02-durable-config.md, "Native Windows adapter
//! decisions". Every managed object is an immediate child of one validated,
//! fixed NTFS root. Tokens carry an adapter-instance nonce so foreign or stale
//! tokens are rejected before mutation. Pure outcome policy lives in
//! `config_publication`; this module performs the native calls.
#![allow(unsafe_code)]
// Round 10 base: helpers and token fields are used as each workstream lands.
#![allow(dead_code)]

mod names;
mod observe;
mod publish;
mod quarantine;
mod temporary;
mod writer;

pub use names::{ManagedName, Role};

use crate::config_filesystem::{FileStamp, WindowsConfigReader};
use drape_core::domain::Guid;
use drape_core::ports::{
    Cancellation, ConfigCommit, ConfigCommitOutcome, ConfigRead, FileSystem, FileSystemError,
    QuarantineOutcome, TemporaryCleanup,
};
use std::fs::File;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Opaque file token: a managed basename and role, plus the observed object
/// identity for backups/quarantine. The current token is a logical locator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileToken {
    pub(crate) nonce: u64,
    pub(crate) name: ManagedName,
    pub(crate) identity: Option<FileStamp>,
}

/// Opaque revision: observed identity/metadata and exact bounded bytes.
/// Only a current-config revision from the live `current_epoch` may be replaced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevisionToken {
    pub(crate) nonce: u64,
    pub(crate) role: Role,
    pub(crate) stamp: FileStamp,
    pub(crate) bytes: Vec<u8>,
    pub(crate) replaceable: bool,
    pub(crate) current_epoch: u64,
}

/// Owned writer: the exclusive `config.writer.lock` handle and its generation.
#[derive(Debug)]
pub struct WriterToken {
    pub(crate) nonce: u64,
    pub(crate) generation: u64,
    pub(crate) lock: File,
}

/// Owned temporary output created by one writer generation.
#[derive(Debug)]
pub struct TemporaryToken {
    pub(crate) nonce: u64,
    pub(crate) writer_generation: u64,
    pub(crate) name: ManagedName,
    /// Open while writing/syncing; closed (None) before publication or cleanup.
    pub(crate) file: Option<File>,
    pub(crate) stamp: Option<FileStamp>,
    /// Bytes from the one complete write, used to verify before publication.
    pub(crate) expected: Vec<u8>,
    pub(crate) lifecycle: crate::config_publication::TemporaryLifecycle,
}

/// Root-confined config storage on a validated local NTFS directory.
#[derive(Debug)]
pub struct WindowsFileSystem {
    pub(crate) root: WindowsConfigReader,
    pub(crate) nonce: u64,
    pub(crate) next_generation: u64,
    pub(crate) active_writer: Option<u64>,
    /// Bumped by every successful commit/quarantine: older current revisions
    /// can no longer authorise replacement.
    pub(crate) current_epoch: u64,
    /// Set after an indeterminate outcome; blocks all further mutation.
    pub(crate) reconciliation_required: bool,
}

impl WindowsFileSystem {
    /// Open an existing root. Creates nothing; unsupported roots fail closed.
    ///
    /// # Errors
    /// `Unsupported` for non-local/non-NTFS/reparse roots, else the native error.
    pub fn open(root: &Path) -> Result<Self, FileSystemError> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let nonce = (u64::from(std::process::id()) << 32) | NEXT.fetch_add(1, Ordering::Relaxed);
        Ok(Self {
            root: WindowsConfigReader::open(root)?,
            nonce,
            next_generation: 1,
            active_writer: None,
            current_epoch: 0,
            reconciliation_required: false,
        })
    }

    pub(crate) fn path(&self, name: &ManagedName) -> PathBuf {
        self.root.root().join(name.basename())
    }

    pub(crate) fn check_writer(&self, writer: &WriterToken) -> Result<(), FileSystemError> {
        if writer.nonce != self.nonce || self.active_writer != Some(writer.generation) {
            return Err(FileSystemError::InvalidToken);
        }
        if self.reconciliation_required {
            return Err(FileSystemError::Unavailable);
        }
        Ok(())
    }

    pub(crate) fn check_file(&self, file: &FileToken) -> Result<(), FileSystemError> {
        if file.nonce != self.nonce {
            return Err(FileSystemError::InvalidToken);
        }
        Ok(())
    }

    pub(crate) fn check_revision(&self, revision: &RevisionToken) -> Result<(), FileSystemError> {
        if revision.nonce != self.nonce {
            return Err(FileSystemError::InvalidToken);
        }
        Ok(())
    }

    pub(crate) fn check_temporary(
        &self,
        writer: &WriterToken,
        temporary: &TemporaryToken,
    ) -> Result<(), FileSystemError> {
        self.check_writer(writer)?;
        if temporary.nonce != self.nonce || temporary.writer_generation != writer.generation {
            return Err(FileSystemError::InvalidToken);
        }
        Ok(())
    }
}

impl FileSystem for WindowsFileSystem {
    type File = FileToken;
    type Revision = RevisionToken;
    type Writer = WriterToken;
    type Temporary = TemporaryToken;

    fn current_config(&self) -> FileToken {
        FileToken {
            nonce: self.nonce,
            name: ManagedName::Current,
            identity: None,
        }
    }

    fn acquire_writer(&mut self) -> Result<WriterToken, FileSystemError> {
        writer::acquire(self)
    }

    fn read_config(
        &self,
        file: &FileToken,
        byte_limit: NonZeroUsize,
        cancellation: &Cancellation,
    ) -> Result<ConfigRead<RevisionToken>, FileSystemError> {
        observe::read(self, file, byte_limit, cancellation)
    }

    fn list_backups(
        &self,
        entry_limit: NonZeroUsize,
        cancellation: &Cancellation,
    ) -> Result<Vec<FileToken>, FileSystemError> {
        observe::list_backups(self, entry_limit, cancellation)
    }

    fn create_temporary(
        &mut self,
        writer: &WriterToken,
        temporary_id: Guid,
    ) -> Result<TemporaryToken, FileSystemError> {
        temporary::create(self, writer, temporary_id)
    }

    fn write_temporary(
        &mut self,
        writer: &WriterToken,
        temporary: &mut TemporaryToken,
        bytes: &[u8],
        cancellation: &Cancellation,
    ) -> Result<(), FileSystemError> {
        temporary::write(self, writer, temporary, bytes, cancellation)
    }

    fn sync_temporary(
        &mut self,
        writer: &WriterToken,
        temporary: &mut TemporaryToken,
        cancellation: &Cancellation,
    ) -> Result<(), FileSystemError> {
        temporary::sync(self, writer, temporary, cancellation)
    }

    fn commit_temporary(
        &mut self,
        writer: &WriterToken,
        temporary: &mut TemporaryToken,
        mode: ConfigCommit<RevisionToken>,
    ) -> ConfigCommitOutcome<FileToken, RevisionToken> {
        publish::commit(self, writer, temporary, mode)
    }

    fn quarantine_current(
        &mut self,
        writer: &WriterToken,
        expected_revision: &RevisionToken,
        quarantine_id: Guid,
    ) -> QuarantineOutcome<FileToken> {
        quarantine::quarantine_current(self, writer, expected_revision, quarantine_id)
    }

    fn remove_backup(
        &mut self,
        writer: &WriterToken,
        backup: &FileToken,
        expected_revision: &RevisionToken,
    ) -> Result<(), FileSystemError> {
        quarantine::remove_backup(self, writer, backup, expected_revision)
    }

    fn cleanup_temporary(
        &mut self,
        writer: &WriterToken,
        temporary: &mut TemporaryToken,
    ) -> Result<TemporaryCleanup, FileSystemError> {
        temporary::cleanup(self, writer, temporary)
    }

    fn release_writer(&mut self, writer: WriterToken) -> Result<(), FileSystemError> {
        writer::release(self, writer)
    }
}

#[cfg(test)]
pub(crate) mod test_root {
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    /// Unique temp directory; removes only its own immediate files on drop.
    pub(crate) struct TestRoot(pub(crate) PathBuf);

    impl TestRoot {
        pub(crate) fn new(tag: &str) -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let root = std::env::temp_dir().join(format!(
                "drape-cfg-{tag}-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            std::fs::create_dir(&root).unwrap();
            Self(root)
        }
    }

    impl Drop for TestRoot {
        fn drop(&mut self) {
            if let Ok(entries) = std::fs::read_dir(&self.0) {
                for entry in entries.flatten() {
                    let _ = std::fs::remove_file(entry.path());
                }
            }
            let _ = std::fs::remove_dir(&self.0);
        }
    }
}
