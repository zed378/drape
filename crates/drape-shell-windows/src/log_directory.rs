//! Bounded, basename-only access to Drape's local log directory.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

const MAX_LIST_ENTRIES: usize = 1024;

/// Basename-only access to the Drape log folder; never accepts paths.
#[derive(Debug)]
pub struct LogDirectory {
    root: PathBuf,
}

impl LogDirectory {
    /// Opens the per-user local Drape log folder using Windows Known Folders.
    pub fn open_default() -> io::Result<Self> {
        #[cfg(windows)]
        {
            Self::open_at(native::local_app_data()?.join("Drape").join("logs"))
        }
        #[cfg(not(windows))]
        {
            Err(io::Error::from(io::ErrorKind::Unsupported))
        }
    }

    /// Opens an adapter root, creating it if needed. For tests and platform adapters only;
    /// this must not be used to accept a user-supplied log path.
    pub fn open_at(root: PathBuf) -> io::Result<Self> {
        fs::create_dir_all(&root)?;
        if !root.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::NotADirectory,
                "log root is not a directory",
            ));
        }
        Ok(Self { root })
    }

    /// Appends bytes to a named daily log file.
    pub fn append(&self, name: &str, bytes: &[u8]) -> io::Result<()> {
        validate_name(name)?;
        let path = self.root.join(name);
        if let Ok(metadata) = fs::symlink_metadata(&path) {
            reject_non_regular(&metadata)?;
        }
        let mut file = open_append(&path)?;
        reject_non_regular(&file.metadata()?)?;
        file.write_all(bytes)
    }

    /// Lists valid log basenames, bounded to a fixed maximum count.
    pub fn list(&self) -> io::Result<Vec<String>> {
        let mut names = Vec::new();
        for entry in fs::read_dir(&self.root)? {
            let entry = entry?;
            let name = match entry.file_name().into_string() {
                Ok(name) => name,
                Err(_) => continue,
            };
            if !is_valid_name(&name) {
                continue;
            }
            let metadata = match fs::symlink_metadata(entry.path()) {
                Ok(metadata) => metadata,
                Err(_) => continue,
            };
            if !metadata.file_type().is_file() {
                continue;
            }
            names.push(name);
            if names.len() == MAX_LIST_ENTRIES {
                break;
            }
        }
        names.sort_unstable();
        Ok(names)
    }

    /// Deletes one named log file.
    pub fn delete(&self, name: &str) -> io::Result<()> {
        validate_name(name)?;
        let path = self.root.join(name);
        let metadata = fs::symlink_metadata(&path)?;
        reject_non_regular(&metadata)?;
        fs::remove_file(path)
    }
}

fn validate_name(name: &str) -> io::Result<()> {
    if is_valid_name(name) {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "invalid log basename",
        ))
    }
}

fn is_valid_name(name: &str) -> bool {
    let b = name.as_bytes();
    if b.len() != 20 || !name.is_ascii() || !name.starts_with("drape-") || !name.ends_with(".log") {
        return false;
    }
    if b[10] != b'-' || b[13] != b'-' {
        return false;
    }
    if !b[6..10]
        .iter()
        .chain(&b[11..13])
        .chain(&b[14..16])
        .all(u8::is_ascii_digit)
    {
        return false;
    }
    let month = u16::from(b[11] - b'0') * 10 + u16::from(b[12] - b'0');
    let day = u16::from(b[14] - b'0') * 10 + u16::from(b[15] - b'0');
    if !(1..=12).contains(&month) || day == 0 {
        return false;
    }
    let year = u16::from(b[6] - b'0') * 1000
        + u16::from(b[7] - b'0') * 100
        + u16::from(b[8] - b'0') * 10
        + u16::from(b[9] - b'0');
    let max_day = match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    day <= max_day
}

fn reject_non_regular(metadata: &fs::Metadata) -> io::Result<()> {
    if metadata.file_type().is_symlink() || !metadata.file_type().is_file() {
        Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "log entry is not a regular file",
        ))
    } else {
        Ok(())
    }
}

#[cfg(windows)]
fn open_append(path: &Path) -> io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt;
    OpenOptions::new()
        .append(true)
        .create(true)
        .share_mode(1 | 2 | 4)
        .custom_flags(0x0020_0000)
        .open(path)
}

#[cfg(unix)]
fn open_append(path: &Path) -> io::Result<File> {
    use std::os::unix::fs::OpenOptionsExt;
    OpenOptions::new()
        .append(true)
        .create(true)
        .custom_flags(0x20000)
        .open(path)
}

#[cfg(not(any(windows, unix)))]
fn open_append(path: &Path) -> io::Result<File> {
    OpenOptions::new().append(true).create(true).open(path)
}

/// `%LOCALAPPDATA%` through the Known Folder API (never environment guesses).
///
/// # Errors
/// Returns the native lookup failure.
#[cfg(windows)]
pub fn local_app_data() -> io::Result<PathBuf> {
    native::local_app_data()
}

/// The Drape config root `%LOCALAPPDATA%\Drape`, without creating it.
///
/// # Errors
/// Returns the native lookup failure.
#[cfg(windows)]
pub fn config_root() -> io::Result<PathBuf> {
    Ok(native::local_app_data()?.join("Drape"))
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod native {
    use super::*;
    use std::os::windows::ffi::OsStringExt;
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{FOLDERID_LocalAppData, KF_FLAG_DEFAULT, SHGetKnownFolderPath};
    use windows::core::PWSTR;

    pub fn local_app_data() -> io::Result<PathBuf> {
        // SAFETY: the static known-folder GUID and default token are valid; success transfers a CoTaskMem allocation.
        let path = KnownPath(
            unsafe { SHGetKnownFolderPath(&FOLDERID_LocalAppData, KF_FLAG_DEFAULT, None) }
                .map_err(|e| io::Error::from_raw_os_error(e.code().0))?,
        );
        if path.0.is_null() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "known folder path is null",
            ));
        }
        // SAFETY: the returned buffer is NUL-terminated and remains owned by path while copied.
        let value = std::ffi::OsString::from_wide(unsafe { path.0.as_wide() });
        if value.is_empty() {
            Err(io::Error::new(
                io::ErrorKind::NotFound,
                "known folder path is empty",
            ))
        } else {
            Ok(value.into())
        }
    }

    struct KnownPath(PWSTR);
    impl Drop for KnownPath {
        fn drop(&mut self) {
            // SAFETY: this unique CoTaskMem allocation is released exactly once.
            unsafe { CoTaskMemFree(Some(self.0.as_ptr().cast())) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            loop {
                let p = std::env::temp_dir().join(format!(
                    "drape-log-{}-{}",
                    std::process::id(),
                    NEXT.fetch_add(1, Ordering::Relaxed)
                ));
                match fs::create_dir(&p) {
                    Ok(()) => return Self(p),
                    Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                    Err(e) => panic!("{e}"),
                }
            }
        }
        fn open(&self) -> LogDirectory {
            LogDirectory::open_at(self.0.clone()).unwrap()
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    #[test]
    fn rejects_names_with_separators_dots_or_wrong_shape() {
        let f = Fixture::new();
        let d = f.open();
        for n in [
            "",
            ".",
            "..",
            "../drape-2026-12-10.log",
            r"a\drape-2026-12-10.log",
            "/drape-2026-12-10.log",
            "drape-2026-12-10.log/",
            "drape-2026-12-10.log:stream",
            "drape-2026-12-10..log",
            "drape-2026-12-10.LOG",
            "drape-2026-1-10.log",
            "drape-202x-12-10.log",
            "drape-2026-12-10.log\0",
            "drape-2026-12-10.log ",
            "drape-2026-12-é.log",
            "drape-2026-00-10.log",
            "drape-2026-02-30.log",
        ] {
            assert_eq!(
                d.append(n, b"x").unwrap_err().kind(),
                io::ErrorKind::InvalidInput
            );
            assert_eq!(d.delete(n).unwrap_err().kind(), io::ErrorKind::InvalidInput);
        }
    }
    #[test]
    fn append_creates_then_appends_bytes() {
        let f = Fixture::new();
        let d = LogDirectory::open_at(f.0.join("nested/logs")).unwrap();
        d.append("drape-2026-12-10.log", b"first\0").unwrap();
        d.append("drape-2026-12-10.log", b"second\n").unwrap();
        assert_eq!(
            fs::read(f.0.join("nested/logs/drape-2026-12-10.log")).unwrap(),
            b"first\0second\n"
        );
    }
    #[test]
    fn list_returns_only_basenames_and_skips_directories() {
        let f = Fixture::new();
        let d = f.open();
        fs::write(f.0.join("drape-2026-12-10.log"), b"a").unwrap();
        fs::write(f.0.join("unrelated.txt"), b"b").unwrap();
        fs::create_dir(f.0.join("drape-2026-12-11.log")).unwrap();
        assert_eq!(d.list().unwrap(), ["drape-2026-12-10.log"]);
    }
    #[test]
    fn delete_removes_only_the_named_log() {
        let f = Fixture::new();
        let d = f.open();
        for n in [
            "drape-2026-12-10.log",
            "drape-2026-12-11.log",
            "unrelated.txt",
        ] {
            fs::write(f.0.join(n), b"keep").unwrap();
        }
        d.delete("drape-2026-12-10.log").unwrap();
        assert!(!f.0.join("drape-2026-12-10.log").exists());
        assert_eq!(fs::read(f.0.join("drape-2026-12-11.log")).unwrap(), b"keep");
        assert_eq!(fs::read(f.0.join("unrelated.txt")).unwrap(), b"keep");
    }
    #[test]
    fn append_and_delete_refuse_directory_leaves() {
        let f = Fixture::new();
        let d = f.open();
        fs::create_dir(f.0.join("drape-2026-12-10.log")).unwrap();
        assert!(d.append("drape-2026-12-10.log", b"x").is_err());
        assert!(d.delete("drape-2026-12-10.log").is_err());
    }
    #[test]
    fn list_has_a_fixed_count_bound() {
        let f = Fixture::new();
        let d = f.open();
        for y in 1000..2026 {
            fs::write(f.0.join(format!("drape-{y:04}-01-01.log")), b"").unwrap();
        }
        assert_eq!(d.list().unwrap().len(), 1024);
    }
    #[cfg(unix)]
    #[test]
    fn symlink_leaves_are_refused_and_non_utf8_names_are_skipped() {
        use std::ffi::OsString;
        use std::os::unix::ffi::OsStringExt;
        use std::os::unix::fs::symlink;
        let f = Fixture::new();
        let d = f.open();
        let target = f.0.join("target");
        fs::write(&target, b"unchanged").unwrap();
        symlink(&target, f.0.join("drape-2026-12-10.log")).unwrap();
        fs::write(f.0.join(OsString::from_vec(vec![0xff])), b"").unwrap();
        assert!(d.append("drape-2026-12-10.log", b"x").is_err());
        assert!(d.delete("drape-2026-12-10.log").is_err());
        assert!(d.list().unwrap().is_empty());
        assert_eq!(fs::read(target).unwrap(), b"unchanged");
    }
}
