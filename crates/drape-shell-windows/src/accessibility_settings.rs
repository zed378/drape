//! Read-only high-contrast snapshots; scheme names are never included in debug output.

/// Maximum number of UTF-16 code units copied from a scheme name.
pub const MAX_SCHEME_NAME_UNITS: usize = 256;

/// Owned, platform-neutral snapshot. Do not log or persist the scheme name.
#[derive(Clone, PartialEq, Eq)]
pub struct HighContrastSettings {
    pub high_contrast_on: bool,
    /// Absent for a null or empty name; invalid UTF-16 is replaced lossily.
    pub scheme_name: Option<String>,
}

impl std::fmt::Debug for HighContrastSettings {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("HighContrastSettings")
            .field("high_contrast_on", &self.high_contrast_on)
            .field(
                "scheme_name",
                &self.scheme_name.as_ref().map(|_| "[redacted]"),
            )
            .finish()
    }
}

/// Inject into App consumers; fakes need no Windows types or native calls.
pub trait HighContrastReader {
    type Error;

    /// Read a snapshot without changing settings.
    ///
    /// # Errors
    /// Returns the adapter's error when the setting cannot be queried.
    fn read_high_contrast(&self) -> Result<HighContrastSettings, Self::Error>;
}

/// Read neutral preferences, discarding the shell snapshot's scheme name.
///
/// # Errors
/// Returns the reader's error unchanged if the query fails.
pub fn read_accessibility_preferences<R: HighContrastReader + ?Sized>(
    reader: &R,
) -> Result<drape_core::AccessibilityPreferences, R::Error> {
    reader
        .read_high_contrast()
        .map(|settings| drape_core::AccessibilityPreferences {
            high_contrast: settings.high_contrast_on,
        })
}

#[cfg(any(windows, test))]
struct RawHighContrast<'a> {
    flags: u32,
    // None represents a null native scheme pointer; slices have validated bounds.
    scheme_name: Option<&'a [u16]>,
}

#[cfg(any(windows, test))]
impl RawHighContrast<'_> {
    fn into_setting(self) -> HighContrastSettings {
        let units: Vec<u16> = self
            .scheme_name
            .unwrap_or_default()
            .iter()
            .copied()
            .take(MAX_SCHEME_NAME_UNITS)
            .take_while(|unit| *unit != 0)
            .collect();
        HighContrastSettings {
            // HCF_HIGHCONTRASTON is bit 0; other capability/preference flags are independent.
            high_contrast_on: self.flags & 1 != 0,
            scheme_name: (!units.is_empty()).then(|| String::from_utf16_lossy(&units)),
        }
    }
}

#[cfg(windows)]
pub use native::WindowsHighContrastReader;

#[cfg(windows)]
#[allow(unsafe_code)]
mod native {
    use super::{HighContrastReader, HighContrastSettings, MAX_SCHEME_NAME_UNITS, RawHighContrast};
    use windows::Win32::UI::Accessibility::HIGHCONTRASTW;
    use windows::Win32::UI::WindowsAndMessaging::{
        SPI_GETHIGHCONTRAST, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
    };

    pub(super) const QUERY_FLAGS: SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS =
        SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0);

    /// Stateless reader; borrows the system-owned name only during each query.
    #[derive(Debug, Default, Clone, Copy)]
    pub struct WindowsHighContrastReader;

    impl HighContrastReader for WindowsHighContrastReader {
        type Error = windows::core::Error;

        fn read_high_contrast(&self) -> Result<HighContrastSettings, Self::Error> {
            let mut raw = HIGHCONTRASTW {
                cbSize: std::mem::size_of::<HIGHCONTRASTW>() as u32,
                ..Default::default()
            };
            // SAFETY: raw is exclusively borrowed, correctly sized and alive for this synchronous
            // call on the current thread. The GET action and zero flags cannot update settings.
            unsafe {
                SystemParametersInfoW(
                    SPI_GETHIGHCONTRAST,
                    raw.cbSize,
                    Some(std::ptr::from_mut(&mut raw).cast()),
                    QUERY_FLAGS,
                )?;
            }
            let mut units = [0u16; MAX_SCHEME_NAME_UNITS];
            let scheme_name = if raw.lpszDefaultScheme.is_null() {
                None
            } else {
                for (offset, unit) in units.iter_mut().enumerate() {
                    // SAFETY: a successful GET returns a borrowed, system-owned NUL-terminated
                    // UTF-16 string. Read on this thread before any subsequent native query,
                    // stopping at NUL or the cap; never write to, retain or free that pointer.
                    let value = unsafe { raw.lpszDefaultScheme.0.add(offset).read() };
                    *unit = value;
                    if value == 0 {
                        break;
                    }
                }
                Some(units.as_slice())
            };
            Ok(RawHighContrast {
                flags: raw.dwFlags.0,
                scheme_name,
            }
            .into_setting())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakePreferencesReader(Result<HighContrastSettings, &'static str>);

    impl HighContrastReader for FakePreferencesReader {
        type Error = &'static str;

        fn read_high_contrast(&self) -> Result<HighContrastSettings, Self::Error> {
            self.0.clone()
        }
    }

    #[test]
    fn high_contrast_reader_maps_to_neutral_preferences_without_scheme_name() {
        for enabled in [false, true] {
            for scheme_name in [None, Some("Synthetic private scheme".into())] {
                let reader = FakePreferencesReader(Ok(HighContrastSettings {
                    high_contrast_on: enabled,
                    scheme_name,
                }));
                let preferences = read_accessibility_preferences(&reader).unwrap();
                let drape_core::AccessibilityPreferences { high_contrast } = preferences;
                assert_eq!(high_contrast, enabled);
                assert!(!format!("{preferences:?}").contains("Synthetic private scheme"));
            }
        }
    }

    #[test]
    fn high_contrast_reader_preserves_query_failure() {
        let reader = FakePreferencesReader(Err("synthetic query failure"));
        assert_eq!(
            read_accessibility_preferences(&reader),
            Err("synthetic query failure")
        );
    }

    #[cfg(windows)]
    #[test]
    fn windows_capabilities_report_high_contrast_query_only_with_reader() {
        fn assert_reader_exists(_: &impl HighContrastReader) {}
        assert_reader_exists(&WindowsHighContrastReader);
        let expected = drape_core::PlatformCapabilities {
            high_contrast_query: true,
            ..Default::default()
        };
        assert_eq!(crate::capabilities(), expected);
    }

    #[cfg(not(windows))]
    #[test]
    fn non_windows_capabilities_do_not_report_high_contrast_query() {
        assert_eq!(
            crate::capabilities(),
            drape_core::PlatformCapabilities::default()
        );
    }

    #[test]
    fn high_contrast_flag_maps_to_neutral_setting() {
        let name = [b'T' as u16, b'e' as u16, b's' as u16, b't' as u16, 0, 88];
        for (flags, expected) in [(0, false), (1, true), (2, false), (0xffff_ffff, true)] {
            let setting = RawHighContrast {
                flags,
                scheme_name: Some(&name),
            }
            .into_setting();
            assert_eq!(setting.high_contrast_on, expected);
            assert_eq!(setting.scheme_name.as_deref(), Some("Test"));
        }
    }

    #[test]
    fn null_or_unterminated_scheme_name_is_bounded() {
        for scheme_name in [None, Some(&[][..]), Some(&[0][..])] {
            assert!(
                RawHighContrast {
                    flags: 0,
                    scheme_name
                }
                .into_setting()
                .scheme_name
                .is_none()
            );
        }
        let oversized = vec![b'x' as u16; MAX_SCHEME_NAME_UNITS + 100];
        let setting = RawHighContrast {
            flags: 1,
            scheme_name: Some(&oversized),
        }
        .into_setting();
        assert_eq!(
            setting.scheme_name.unwrap().encode_utf16().count(),
            MAX_SCHEME_NAME_UNITS
        );
        let short = [b'y' as u16; 3];
        assert_eq!(
            RawHighContrast {
                flags: 0,
                scheme_name: Some(&short)
            }
            .into_setting()
            .scheme_name
            .as_deref(),
            Some("yyy")
        );
        let mut boundary = vec![b'z' as u16; MAX_SCHEME_NAME_UNITS + 1];
        boundary[MAX_SCHEME_NAME_UNITS] = 0;
        assert_eq!(
            RawHighContrast {
                flags: 0,
                scheme_name: Some(&boundary)
            }
            .into_setting()
            .scheme_name
            .unwrap()
            .encode_utf16()
            .count(),
            MAX_SCHEME_NAME_UNITS
        );
        let invalid = [0xd800, 0];
        assert_eq!(
            RawHighContrast {
                flags: 0,
                scheme_name: Some(&invalid)
            }
            .into_setting()
            .scheme_name
            .as_deref(),
            Some("\u{fffd}")
        );
    }

    #[test]
    fn fake_reader_returns_neutral_settings() {
        struct FakeReader;
        impl HighContrastReader for FakeReader {
            type Error = std::convert::Infallible;

            fn read_high_contrast(&self) -> Result<HighContrastSettings, Self::Error> {
                Ok(HighContrastSettings {
                    high_contrast_on: true,
                    scheme_name: Some("Synthetic".into()),
                })
            }
        }
        let reader: &dyn HighContrastReader<Error = std::convert::Infallible> = &FakeReader;
        let setting = reader.read_high_contrast().unwrap();
        assert!(setting.high_contrast_on);
        assert!(!format!("{setting:?}").contains("Synthetic"));
    }

    #[test]
    fn reading_high_contrast_never_writes_settings() {
        // Review guard: the production adapter references only the GET action and zero update flags.
        let production = include_str!("accessibility_settings.rs")
            .split("#[cfg(test)]")
            .next()
            .unwrap();
        let actions: Vec<_> = production
            .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .filter(|word| word.starts_with("SPI_"))
            .collect();
        assert!(!actions.is_empty());
        assert!(
            actions
                .iter()
                .all(|action| *action == "SPI_GETHIGHCONTRAST")
        );
        #[cfg(windows)]
        {
            assert_eq!(native::QUERY_FLAGS.0, 0);
        }
    }

    #[cfg(windows)]
    #[test]
    fn reading_current_high_contrast_succeeds() {
        assert!(WindowsHighContrastReader.read_high_contrast().is_ok());
    }
}
