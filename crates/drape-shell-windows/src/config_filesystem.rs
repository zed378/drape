//! Experimental R1-02 current-config reader. No publication or mutation support.
//!
//! This shell-local seam does not implement FileSystem, enable capabilities or
//! select a configuration location. Native confinement acceptance remains open.
//! Drive-letter alias mappings are not pinned by the retained directory handles;
//! substituted/rebound mappings remain an unresolved production-admission blocker.

#![allow(unsafe_code)]

use drape_core::ports::{Cancellation, ConfigRead, FileSystemError};

use std::fs::{File, OpenOptions};
use std::io::{self, Read};
use std::num::NonZeroUsize;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Storage::FileSystem::{
    BY_HANDLE_FILE_INFORMATION, FILE_TYPE_DISK, GetDriveTypeW, GetFileInformationByHandle,
    GetFileType, GetVolumeInformationByHandleW,
};
use windows::core::PCWSTR;

const OPEN_NOFOLLOW_DIRECTORY: u32 = 0x0020_0000 | 0x0200_0000;
const SHARE_READ: u32 = 1;
const SHARE_WRITE: u32 = 2;
const UNSUPPORTED_ATTRIBUTES: u32 = 0x400 | 0x1000 | 0x40000 | 0x400000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FileStamp {
    pub(crate) volume: u32,
    pub(crate) identity: u64,
    pub(crate) size: u64,
    pub(crate) created: u64,
    pub(crate) written: u64,
    pub(crate) attributes: u32,
    pub(crate) links: u32,
}

pub(crate) fn map_io(error: io::Error) -> FileSystemError {
    match error.raw_os_error() {
        Some(2 | 3) => FileSystemError::NotFound,
        Some(5) => FileSystemError::AccessDenied,
        Some(32 | 33) => FileSystemError::Conflict,
        _ => FileSystemError::Unavailable,
    }
}

pub(crate) fn map_native(error: windows::core::Error) -> FileSystemError {
    map_io(io::Error::from_raw_os_error(
        (error.code().0 as u32 & 0xffff) as i32,
    ))
}

pub(crate) fn stamp(file: &File) -> Result<FileStamp, FileSystemError> {
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    let handle = HANDLE(file.as_raw_handle());
    // SAFETY: file owns a live handle for both calls; info is writable and lives
    // through the synchronous API. Neither API transfers handle ownership.
    unsafe {
        if GetFileType(handle) != FILE_TYPE_DISK {
            return Err(FileSystemError::Unsupported);
        }
        GetFileInformationByHandle(handle, &mut info).map_err(map_native)?;
    }
    let pair = |high: u32, low: u32| (u64::from(high) << 32) | u64::from(low);
    if info.dwFileAttributes & UNSUPPORTED_ATTRIBUTES != 0 {
        return Err(FileSystemError::Unsupported);
    }
    Ok(FileStamp {
        volume: info.dwVolumeSerialNumber,
        identity: pair(info.nFileIndexHigh, info.nFileIndexLow),
        size: pair(info.nFileSizeHigh, info.nFileSizeLow),
        created: pair(
            info.ftCreationTime.dwHighDateTime,
            info.ftCreationTime.dwLowDateTime,
        ),
        written: pair(
            info.ftLastWriteTime.dwHighDateTime,
            info.ftLastWriteTime.dwLowDateTime,
        ),
        attributes: info.dwFileAttributes,
        links: info.nNumberOfLinks,
    })
}

fn root_chain(root: &Path) -> Result<Vec<PathBuf>, FileSystemError> {
    let mut units: Vec<u16> = root.as_os_str().encode_wide().collect();
    if units.len() > 32767
        || units.len() < 4
        || !matches!(units[0], 65..=90 | 97..=122)
        || units[1..3] != [58, 92]
        || units.iter().any(|unit| *unit == 0 || *unit == 47)
    {
        return Err(FileSystemError::Unsupported);
    }
    if units.last() == Some(&92) {
        units.pop();
    }
    let mut result = vec![PathBuf::from(String::from_utf16(&units[..3]).unwrap())];
    let mut path = result[0].clone();
    for name in units[3..].split(|unit| *unit == 92) {
        if name.is_empty() || name.contains(&58) || matches!(name.last(), Some(32 | 46)) {
            return Err(FileSystemError::Unsupported);
        }
        let base: Vec<u16> = name
            .iter()
            .take_while(|u| **u != 46)
            .map(|u| if (97..=122).contains(u) { u - 32 } else { *u })
            .collect();
        if ["CON", "PRN", "AUX", "NUL"]
            .iter()
            .any(|n| base == n.encode_utf16().collect::<Vec<_>>())
            || (base.len() == 4
                && (base[..3] == [67, 79, 77] || base[..3] == [76, 80, 84])
                && (49..=57).contains(&base[3]))
        {
            return Err(FileSystemError::Unsupported);
        }
        use std::os::windows::ffi::OsStringExt;
        path.push(std::ffi::OsString::from_wide(name));
        result.push(path.clone());
    }
    Ok(result)
}

pub(crate) fn open_read(path: &Path) -> Result<File, FileSystemError> {
    OpenOptions::new()
        .read(true)
        .share_mode(SHARE_READ)
        .custom_flags(OPEN_NOFOLLOW_DIRECTORY)
        .open(path)
        .map_err(map_io)
}

/// Experimental read observation, deliberately unusable as a replacement token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadRevision {
    stamp: FileStamp,
    exact_bytes: Vec<u8>,
}

/// Read-only experiment; supplied roots must be isolated or Drape-owned.
#[derive(Debug)]
pub struct WindowsConfigReader {
    root: PathBuf,
    volume: u32,
    // Keep every checked ancestor protected against write/delete access until
    // all synchronous reads and the reader itself have ended.
    _ancestors: Vec<File>,
}

impl WindowsConfigReader {
    /// Establish a supported existing root without creating any object.
    pub fn open(root: &Path) -> Result<Self, FileSystemError> {
        let chain = root_chain(root)?;
        let drive: Vec<u16> = chain[0].as_os_str().encode_wide().chain(Some(0)).collect();
        // SAFETY: drive is a live NUL-terminated UTF-16 drive root. This query
        // transfers no resource. DRIVE_FIXED (3) excludes mapped remote drives.
        if unsafe { GetDriveTypeW(PCWSTR(drive.as_ptr())) } != 3 {
            return Err(FileSystemError::Unsupported);
        }
        let mut ancestors = Vec::with_capacity(chain.len());
        let mut volume = None;
        for component in &chain {
            // Directories share read+write but never delete: the root and its
            // ancestors cannot be renamed or removed, while renames inside the
            // root (which open the parent for write access) still succeed.
            let file = OpenOptions::new()
                .read(true)
                .share_mode(SHARE_READ | SHARE_WRITE)
                .custom_flags(OPEN_NOFOLLOW_DIRECTORY)
                .open(component)
                .map_err(map_io)?;
            let observed = stamp(&file)?;
            if observed.attributes & 0x10 == 0
                || volume.is_some_and(|expected| expected != observed.volume)
            {
                return Err(FileSystemError::Unsupported);
            }
            if volume.is_none() {
                let mut filesystem = [0u16; 16];
                // SAFETY: file owns the live disk handle; the fixed output
                // buffer is valid for the synchronous call. No ownership moves.
                unsafe {
                    GetVolumeInformationByHandleW(
                        HANDLE(file.as_raw_handle()),
                        None,
                        None,
                        None,
                        None,
                        Some(&mut filesystem),
                    )
                    .map_err(map_native)?;
                }
                if filesystem[..5] != [78, 84, 70, 83, 0] {
                    return Err(FileSystemError::Unsupported);
                }
                volume = Some(observed.volume);
            }
            ancestors.push(file);
        }
        Ok(Self {
            root: root.to_path_buf(),
            volume: volume.ok_or(FileSystemError::Unsupported)?,
            _ancestors: ancestors,
        })
    }

    /// The validated root directory; managed names are immediate children.
    #[allow(dead_code)] // used by config_store workstreams (round 10)
    pub(crate) fn root(&self) -> &Path {
        &self.root
    }

    /// Volume serial number shared by the root and every managed object.
    #[allow(dead_code)] // used by config_store workstreams (round 10)
    pub(crate) fn volume(&self) -> u32 {
        self.volume
    }

    /// Read config.json only, preserving bounded/cancelled/error distinctions.
    pub fn read_current(
        &self,
        byte_limit: NonZeroUsize,
        cancellation: &Cancellation,
    ) -> Result<ConfigRead<ReadRevision>, FileSystemError> {
        let check = || {
            if cancellation.is_cancelled() {
                Err(FileSystemError::Cancelled)
            } else {
                Ok(())
            }
        };
        check()?;
        let mut file = open_read(&self.root.join("config.json"))?;
        let before = stamp(&file)?;
        if before.volume != self.volume || before.attributes & 0x10 != 0 || before.links != 1 {
            return Err(FileSystemError::Unsupported);
        }
        if before.size > byte_limit.get() as u64 {
            return Err(FileSystemError::TooLarge);
        }
        let expected_size = usize::try_from(before.size).map_err(|_| FileSystemError::TooLarge)?;
        let mut bytes = Vec::new();
        reserve_read_bytes(&mut bytes, expected_size)?;
        let mut scratch = [0u8; 8192];
        loop {
            check()?;
            let remaining = byte_limit.get() - bytes.len();
            let count = if remaining == 0 {
                file.read(&mut scratch[..1]).map_err(map_io)?
            } else {
                let amount = remaining.min(scratch.len());
                file.read(&mut scratch[..amount]).map_err(map_io)?
            };
            check()?;
            if count == 0 {
                break;
            }
            if remaining == 0 {
                return Err(FileSystemError::TooLarge);
            }
            reserve_read_bytes(&mut bytes, count)?;
            bytes.extend_from_slice(&scratch[..count]);
        }
        let after = stamp(&file)?;
        check()?;
        if before != after || bytes.len() as u64 != after.size {
            return Err(FileSystemError::Conflict);
        }
        let mut exact_bytes = Vec::new();
        reserve_read_bytes(&mut exact_bytes, bytes.len())?;
        exact_bytes.extend_from_slice(&bytes);
        let revision = ReadRevision {
            stamp: after,
            exact_bytes,
        };
        Ok(ConfigRead { bytes, revision })
    }
}

pub(crate) fn reserve_read_bytes(
    bytes: &mut Vec<u8>,
    additional: usize,
) -> Result<(), FileSystemError> {
    let required = bytes
        .len()
        .checked_add(additional)
        .ok_or(FileSystemError::TooLarge)?;
    if required > isize::MAX as usize {
        return Err(FileSystemError::TooLarge);
    }
    bytes
        .try_reserve_exact(additional)
        .map_err(|_| FileSystemError::Unavailable)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    struct Fixture(PathBuf);

    impl Fixture {
        fn new() -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let root = std::env::temp_dir().join(format!(
                "drape-a03-read-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&root).unwrap();
            Self(root)
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            // Only this fixture's exclusively created, known immediate files.
            for name in ["config.json", "hardlink.json"] {
                let _ = fs::remove_file(self.0.join(name));
            }
            let _ = fs::remove_dir(&self.0);
        }
    }

    #[test]
    fn native_read_exact_bound_missing_and_oversize_are_distinct() {
        let fixture = Fixture::new();
        let reader = WindowsConfigReader::open(&fixture.0).unwrap();
        let cancellation = Cancellation::default();
        assert_eq!(
            reader.read_current(3.try_into().unwrap(), &cancellation),
            Err(FileSystemError::NotFound)
        );
        fs::write(fixture.0.join("config.json"), b"abc").unwrap();
        let read = reader
            .read_current(3.try_into().unwrap(), &cancellation)
            .unwrap();
        assert_eq!(read.bytes, b"abc");
        assert_eq!(
            reader.read_current(2.try_into().unwrap(), &cancellation),
            Err(FileSystemError::TooLarge)
        );
        assert_eq!(fs::read(fixture.0.join("config.json")).unwrap(), b"abc");
    }

    #[test]
    fn native_read_cancelled_request_never_becomes_missing_or_empty() {
        let fixture = Fixture::new();
        let reader = WindowsConfigReader::open(&fixture.0).unwrap();
        let cancellation = Cancellation::default();
        cancellation.cancel();
        assert_eq!(
            reader.read_current(3.try_into().unwrap(), &cancellation),
            Err(FileSystemError::Cancelled)
        );
    }

    #[test]
    fn native_read_rejects_hardlinked_current_without_changing_bytes() {
        let fixture = Fixture::new();
        fs::write(fixture.0.join("config.json"), b"abc").unwrap();
        fs::hard_link(
            fixture.0.join("config.json"),
            fixture.0.join("hardlink.json"),
        )
        .unwrap();
        let reader = WindowsConfigReader::open(&fixture.0).unwrap();
        assert_eq!(
            reader.read_current(3.try_into().unwrap(), &Cancellation::default()),
            Err(FileSystemError::Unsupported)
        );
        assert_eq!(fs::read(fixture.0.join("hardlink.json")).unwrap(), b"abc");
    }

    #[test]
    fn native_read_rejects_relative_remote_device_and_parent_roots() {
        for root in [
            ".",
            "C:relative",
            r"\\server\share\config",
            r"\\?\C:\config",
            r"C:\a\..\b",
            r"C:\a:stream",
        ] {
            assert_eq!(
                WindowsConfigReader::open(Path::new(root)).err(),
                Some(FileSystemError::Unsupported)
            );
        }
    }

    #[test]
    fn read_allocation_capacity_overflow_returns_typed_error_without_panicking() {
        let mut bytes = Vec::new();
        let observed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            reserve_read_bytes(&mut bytes, usize::MAX)
        }));
        assert!(
            observed.is_ok(),
            "capacity overflow must return a typed error"
        );
        assert_eq!(observed.unwrap(), Err(FileSystemError::TooLarge));
        assert!(bytes.is_empty());
        bytes.push(7);
        assert_eq!(
            reserve_read_bytes(&mut bytes, usize::MAX),
            Err(FileSystemError::TooLarge)
        );
        assert_eq!(bytes, [7]);
    }

    #[test]
    fn native_read_conflicting_writer_is_distinct_and_recovers_after_close() {
        let fixture = Fixture::new();
        let current = fixture.0.join("config.json");
        fs::write(&current, b"abc").unwrap();
        let reader = WindowsConfigReader::open(&fixture.0).unwrap();
        let writer = OpenOptions::new()
            .write(true)
            .share_mode(7)
            .open(&current)
            .unwrap();
        assert_eq!(
            reader.read_current(3.try_into().unwrap(), &Cancellation::default()),
            Err(FileSystemError::Conflict)
        );
        drop(writer);
        assert_eq!(
            reader
                .read_current(3.try_into().unwrap(), &Cancellation::default())
                .unwrap()
                .bytes,
            b"abc"
        );
        assert_eq!(fs::read(&current).unwrap(), b"abc");
    }

    #[test]
    fn native_reader_retains_root_against_rename_delete_until_drop() {
        let fixture = Fixture::new();
        let root = fixture.0.join("locked");
        let renamed = fixture.0.join("renamed");
        fs::create_dir(&root).unwrap();
        let reader = WindowsConfigReader::open(&root).unwrap();
        assert!(fs::rename(&root, &renamed).is_err());
        assert!(fs::remove_dir(&root).is_err());
        assert!(root.is_dir());
        assert!(!renamed.exists());
        drop(reader);
        fs::rename(&root, &renamed).unwrap();
        fs::remove_dir(&renamed).unwrap();
    }

    #[test]
    fn native_read_rejects_directory_leaf_without_changing_it() {
        let fixture = Fixture::new();
        let current = fixture.0.join("config.json");
        fs::create_dir(&current).unwrap();
        let reader = WindowsConfigReader::open(&fixture.0).unwrap();
        assert_eq!(
            reader.read_current(3.try_into().unwrap(), &Cancellation::default()),
            Err(FileSystemError::Unsupported)
        );
        assert!(current.is_dir());
        drop(reader);
        fs::remove_dir(&current).unwrap();
    }
}
