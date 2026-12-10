//! Temporary output lifecycle (spec "Bounded observations and temporary output").
//! Round 10 placeholder: fails closed until its workstream lands.

use super::{TemporaryToken, WindowsFileSystem, WriterToken};
use drape_core::domain::Guid;
use drape_core::ports::{Cancellation, FileSystemError, TemporaryCleanup};

pub(crate) fn create(
    fs: &mut WindowsFileSystem,
    writer: &WriterToken,
    temporary_id: Guid,
) -> Result<TemporaryToken, FileSystemError> {
    let _ = (fs, writer, temporary_id);
    Err(FileSystemError::Unsupported)
}

pub(crate) fn write(
    fs: &mut WindowsFileSystem,
    writer: &WriterToken,
    temporary: &mut TemporaryToken,
    bytes: &[u8],
    cancellation: &Cancellation,
) -> Result<(), FileSystemError> {
    let _ = (fs, writer, temporary, bytes, cancellation);
    Err(FileSystemError::Unsupported)
}

pub(crate) fn sync(
    fs: &mut WindowsFileSystem,
    writer: &WriterToken,
    temporary: &mut TemporaryToken,
    cancellation: &Cancellation,
) -> Result<(), FileSystemError> {
    let _ = (fs, writer, temporary, cancellation);
    Err(FileSystemError::Unsupported)
}

pub(crate) fn cleanup(
    fs: &mut WindowsFileSystem,
    writer: &WriterToken,
    temporary: &mut TemporaryToken,
) -> Result<TemporaryCleanup, FileSystemError> {
    let _ = (fs, writer, temporary);
    Err(FileSystemError::Unsupported)
}
