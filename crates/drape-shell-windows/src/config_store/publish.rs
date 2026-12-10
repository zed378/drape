//! Publication of a synced temporary (spec "Publication and quarantine", "Outcome classification").
//! Round 10 placeholder: fails closed until its workstream lands.

use super::{FileToken, RevisionToken, TemporaryToken, WindowsFileSystem, WriterToken};
use drape_core::ports::{ConfigCommit, ConfigCommitOutcome, FileSystemError};

pub(crate) fn commit(
    fs: &mut WindowsFileSystem,
    writer: &WriterToken,
    temporary: &mut TemporaryToken,
    mode: ConfigCommit<RevisionToken>,
) -> ConfigCommitOutcome<FileToken, RevisionToken> {
    let _ = (fs, writer, temporary, mode);
    ConfigCommitOutcome::NotCommitted(FileSystemError::Unsupported)
}
