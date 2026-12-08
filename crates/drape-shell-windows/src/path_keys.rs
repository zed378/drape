//! Conservative literal Windows path keys; no lookup or filesystem mutation.

use drape_core::domain::PathKey;
use drape_core::ports::{PathKeys, PortError};
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;

const PREFIX: &str = "win-literal-u16-v1:";
const MAX_PATH_UNITS: usize = 32_767;

/// Lookup-free keys for persistence, enumeration and drops using one policy.
///
/// Equal literal UTF-16 sequences produce equal keys. Different literals remain
/// distinct: without lookup the provider cannot prove case sensitivity, aliases,
/// Unicode normalization, reparse targets or extended-prefix equivalence. It does
/// not expand environment expressions or resolve relative paths. Consequently,
/// some aliases of the same file may remain separate domain references.
///
/// This is not an anonymization function: a key encodes the original private path
/// and must not be logged or included in diagnostics. Callers must not persist
/// keys as a substitute for the original path. No capability is enabled.
#[derive(Debug, Default, Clone, Copy)]
pub struct WindowsPathKeys;

impl PathKeys for WindowsPathKeys {
    /// Returns a versioned, injective encoding of the literal UTF-16 units.
    ///
    /// # Errors
    /// Returns `Unavailable` for empty or NUL-containing literals and
    /// `LimitExceeded` above 32,767 UTF-16 units. No input path is opened.
    fn path_key(&self, path: &OsStr) -> Result<PathKey, PortError> {
        // Bound traversal before allocating output; preserve unpaired surrogates
        // instead of using a lossy Unicode conversion that could merge paths.
        let mut length = 0;
        for unit in path.encode_wide() {
            length += 1;
            if length > MAX_PATH_UNITS {
                return Err(PortError::LimitExceeded);
            }
            if unit == 0 {
                return Err(PortError::Unavailable);
            }
        }
        if length == 0 {
            return Err(PortError::Unavailable);
        }
        let mut encoded = String::with_capacity(PREFIX.len() + 4 * length);
        encoded.push_str(PREFIX);
        const HEX: &[u8; 16] = b"0123456789abcdef";
        for unit in path.encode_wide() {
            for shift in [12, 8, 4, 0] {
                encoded.push(char::from(HEX[usize::from((unit >> shift) & 0xf)]));
            }
        }
        PathKey::new(encoded).map_err(|_| PortError::Unavailable)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::{OsStr, OsString};
    use std::os::windows::ffi::OsStringExt;

    fn key(value: &str) -> PathKey {
        WindowsPathKeys.path_key(OsStr::new(value)).unwrap()
    }

    #[test]
    fn literal_keys_are_deterministic_and_versioned() {
        assert_eq!(key("A").as_str(), "win-literal-u16-v1:0041");
        assert_eq!(key(r"C:\missing\item.txt"), key(r"C:\missing\item.txt"));
    }

    #[test]
    fn case_and_unicode_normalization_are_not_guessed() {
        assert_ne!(key(r"C:\Dir\Item"), key(r"c:\dir\item"));
        assert_ne!(key("C:\\caf\u{00e9}"), key("C:\\cafe\u{0301}"));
        assert_ne!(key("C:\\I"), key("C:\\ı"));
    }

    #[test]
    fn stored_environment_syntax_is_literal() {
        assert_ne!(key(r"C:\%USERPROFILE%\item"), key(r"C:\profile\item"));
        assert!(key(r"C:\%USERPROFILE%\item").as_str().contains("0025"));
    }

    #[test]
    fn roots_separators_and_extended_prefixes_are_preserved() {
        for (left, right) in [
            (r"C:\", "C:"),
            (r"\\server\share\", r"\\server\share"),
            (r"\\?\C:\item", r"C:\item"),
            (r"\\?\UNC\server\share\item", r"\\server\share\item"),
            (r"C:\dir\item", "C:/dir/item"),
            (r"C:\dir\..\item", r"C:\item"),
            (r"C:\item.", r"C:\item"),
        ] {
            assert_ne!(key(left), key(right));
        }
    }

    #[test]
    fn unpaired_surrogates_are_distinct_from_replacement_characters() {
        let surrogate = OsString::from_wide(&[0xd800]);
        let replacement = OsString::from_wide(&[0xfffd]);
        assert_ne!(
            WindowsPathKeys.path_key(&surrogate).unwrap(),
            WindowsPathKeys.path_key(&replacement).unwrap()
        );
        assert_eq!(
            WindowsPathKeys.path_key(&surrogate).unwrap().as_str(),
            "win-literal-u16-v1:d800"
        );
    }

    #[test]
    fn fixed_width_encoding_cannot_confuse_code_unit_boundaries() {
        let left = OsString::from_wide(&[0x0001, 0x0023]);
        let right = OsString::from_wide(&[0x0012, 0x0003]);
        assert_ne!(
            WindowsPathKeys.path_key(&left).unwrap(),
            WindowsPathKeys.path_key(&right).unwrap()
        );
        assert_ne!(key("ab"), key("a"));
    }

    #[test]
    fn empty_and_embedded_nul_paths_are_rejected() {
        for path in [OsString::new(), OsString::from_wide(&[65, 0, 66])] {
            assert_eq!(WindowsPathKeys.path_key(&path), Err(PortError::Unavailable));
        }
    }

    #[test]
    fn path_work_is_bounded_in_utf16_units() {
        let maximum = OsString::from_wide(&vec![65; 32_767]);
        let oversized = OsString::from_wide(&vec![65; 32_768]);
        assert_eq!(
            WindowsPathKeys.path_key(&maximum).unwrap().as_str().len(),
            "win-literal-u16-v1:".len() + 4 * 32_767
        );
        assert_eq!(
            WindowsPathKeys.path_key(&oversized),
            Err(PortError::LimitExceeded)
        );
    }

    #[test]
    fn missing_network_and_cloud_literals_need_no_lookup() {
        for path in [
            r"\\unavailable.invalid\share\missing.txt",
            r"C:\missing\OneDrive\offline.txt",
            r"\\?\C:\missing\file.txt",
        ] {
            assert_eq!(key(path), key(path));
        }
    }
}
