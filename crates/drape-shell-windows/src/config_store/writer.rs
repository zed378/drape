//! Writer exclusion through `config.writer.lock` (spec "Confinement and exclusion").
//! Round 10 placeholder: fails closed until its workstream lands.

use super::{WindowsFileSystem, WriterToken};
use drape_core::ports::FileSystemError;

pub(crate) fn acquire(fs: &mut WindowsFileSystem) -> Result<WriterToken, FileSystemError> {
    let _ = fs;
    Err(FileSystemError::Unsupported)
}

pub(crate) fn release(
    fs: &mut WindowsFileSystem,
    writer: WriterToken,
) -> Result<(), FileSystemError> {
    let _ = (fs, writer);
    Err(FileSystemError::Unsupported)
}
