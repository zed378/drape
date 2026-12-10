//! Bounded reads and backup listing (spec "Bounded observations").
//! Round 10 placeholder: fails closed until its workstream lands.

use super::{FileToken, RevisionToken, WindowsFileSystem};
use drape_core::ports::{Cancellation, ConfigRead, FileSystemError};
use std::num::NonZeroUsize;

pub(crate) fn read(
    fs: &WindowsFileSystem,
    file: &FileToken,
    byte_limit: NonZeroUsize,
    cancellation: &Cancellation,
) -> Result<ConfigRead<RevisionToken>, FileSystemError> {
    let _ = (fs, file, byte_limit, cancellation);
    Err(FileSystemError::Unsupported)
}

pub(crate) fn list_backups(
    fs: &WindowsFileSystem,
    entry_limit: NonZeroUsize,
    cancellation: &Cancellation,
) -> Result<Vec<FileToken>, FileSystemError> {
    let _ = (fs, entry_limit, cancellation);
    Err(FileSystemError::Unsupported)
}
