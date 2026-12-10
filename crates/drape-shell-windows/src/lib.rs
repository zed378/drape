//! Windows adapter boundary. Native mutations remain disabled until the safety spike.

/// Reports the Windows read-only high-contrast reader; unverified features stay disabled.
pub fn capabilities() -> drape_core::PlatformCapabilities {
    drape_core::PlatformCapabilities {
        high_contrast_query: cfg!(windows),
        ..Default::default()
    }
}

pub mod accessibility_settings;
pub mod drop_payload;
pub mod guard_ipc;
pub mod guard_pipe;
pub mod icon_pixels;
pub mod icons;
pub mod log_directory;
pub mod ole_registration;
pub mod process_identity;
pub mod single_instance;
pub mod tray;

pub mod config_publication;

#[cfg(windows)]
pub mod config_filesystem;

#[cfg(windows)]
pub mod config_store;

#[cfg(windows)]
pub mod guid;

pub mod hook_state;

pub mod hook_callback;

#[cfg(windows)]
pub mod shell_items;

#[cfg(windows)]
pub mod enumeration;

#[cfg(windows)]
pub mod icon_worker;

#[cfg(windows)]
pub mod path_keys;

/// Minimal renderer-independent entry point reserved for R0-05.
#[cfg(feature = "recovery")]
pub mod recovery {
    /// No readiness, mutation or recovery is claimed by the baseline.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct RecoveryUnavailable;

    impl std::fmt::Display for RecoveryUnavailable {
        fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            formatter.write_str(
                "native recovery is not implemented (R0-05); no desktop state was changed",
            )
        }
    }

    impl std::error::Error for RecoveryUnavailable {}

    /// Fails explicitly until coordinated ownership and verified restoration exist.
    ///
    /// # Errors
    /// Always returns `RecoveryUnavailable` in the foundation baseline.
    pub fn restore_desktop() -> Result<(), RecoveryUnavailable> {
        Err(RecoveryUnavailable)
    }
}
