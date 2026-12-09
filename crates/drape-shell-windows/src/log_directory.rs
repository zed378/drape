//! Per-user Drape log directory. Round 7 placeholder signatures; the owning
//! workstream implements them. Until then every operation reports Unsupported.
use std::io;

/// Basename-only access to the Drape log folder; never accepts paths.
#[derive(Debug)]
pub struct LogDirectory {
    _private: (),
}

impl LogDirectory {
    /// Opens (creating if needed) the per-user local Drape log folder.
    ///
    /// # Errors
    /// Returns an error when the folder cannot be resolved or created.
    pub fn open_default() -> io::Result<Self> {
        Err(io::Error::from(io::ErrorKind::Unsupported))
    }

    /// Appends bytes to the named daily log file.
    ///
    /// # Errors
    /// Rejects invalid names and reports I/O failures.
    pub fn append(&self, _name: &str, _bytes: &[u8]) -> io::Result<()> {
        Err(io::Error::from(io::ErrorKind::Unsupported))
    }

    /// Lists basenames in the folder.
    ///
    /// # Errors
    /// Reports I/O failures.
    pub fn list(&self) -> io::Result<Vec<String>> {
        Err(io::Error::from(io::ErrorKind::Unsupported))
    }

    /// Deletes one named log file.
    ///
    /// # Errors
    /// Rejects invalid names and reports I/O failures.
    pub fn delete(&self, _name: &str) -> io::Result<()> {
        Err(io::Error::from(io::ErrorKind::Unsupported))
    }
}
