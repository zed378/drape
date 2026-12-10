//! Quarantine of the current config and backup removal (spec "Publication and quarantine", "Durability, cleanup").
//! Round 10 placeholder: fails closed until its workstream lands.

use super::{FileToken, RevisionToken, WindowsFileSystem, WriterToken};
use drape_core::domain::Guid;
use drape_core::ports::{FileSystemError, QuarantineOutcome};

pub(crate) fn quarantine_current(
    fs: &mut WindowsFileSystem,
    writer: &WriterToken,
    expected_revision: &RevisionToken,
    quarantine_id: Guid,
) -> QuarantineOutcome<FileToken> {
    let _ = (fs, writer, expected_revision, quarantine_id);
    QuarantineOutcome::NotMoved(FileSystemError::Unsupported)
}

pub(crate) fn remove_backup(
    fs: &mut WindowsFileSystem,
    writer: &WriterToken,
    backup: &FileToken,
    expected_revision: &RevisionToken,
) -> Result<(), FileSystemError> {
    let _ = (fs, writer, backup, expected_revision);
    Err(FileSystemError::Unsupported)
}
