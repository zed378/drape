//! App singleton reservation only; this is not the R0-05 recovery coordinator.

/// Maximum ASCII bytes accepted from the caller's app-scoped opaque user key.
pub const MAX_USER_KEY_BYTES: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameError {
    Empty,
    TooLong,
    InvalidCharacter,
}

/// Validated name; no caller-supplied namespace or embedded terminator is accepted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstanceName(String);

impl InstanceName {
    /// Derives a deterministic Local name without reading user or session state.
    /// The key accepts ASCII letters, digits, dots, underscores and hyphens.
    /// Callers must supply a stable key unique to the intended user and application.
    ///
    /// # Errors
    /// Rejects empty, oversized and non-allowlisted keys before allocating a name.
    pub fn new(session_id: u32, user_key: &str) -> Result<Self, NameError> {
        if user_key.is_empty() {
            return Err(NameError::Empty);
        }
        if user_key.len() > MAX_USER_KEY_BYTES {
            return Err(NameError::TooLong);
        }
        if !user_key
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
        {
            return Err(NameError::InvalidCharacter);
        }
        Ok(Self(format!(r"Local\Drape.App.v1.{session_id}.{user_key}")))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(windows)]
pub use native::{InstanceMutex, InstanceOutcome, current_session_id};

#[cfg(windows)]
#[allow(unsafe_code)]
mod native {
    use super::InstanceName;
    use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
    use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
    use windows::Win32::System::Threading::{CreateMutexW, GetCurrentProcessId};
    use windows::core::PCWSTR;

    /// Owns one kernel handle, never thread ownership of the mutex.
    /// No raw handle escapes and no wait or ReleaseMutex operation is performed.
    #[derive(Debug)]
    pub struct InstanceMutex(HANDLE);

    /// Both successful outcomes retain a handle until the caller drops it.
    /// AlreadyOwned means the name exists, not that an authenticated App is alive.
    #[derive(Debug)]
    #[must_use]
    pub enum InstanceOutcome {
        Acquired(InstanceMutex),
        AlreadyOwned(InstanceMutex),
        Failed(windows::core::Error),
    }

    impl InstanceMutex {
        pub fn create(name: &InstanceName) -> InstanceOutcome {
            let wide: Vec<u16> = name.as_str().encode_utf16().chain(Some(0)).collect();
            // SAFETY: wide is validated, terminated and alive throughout this call.
            // No security pointer is supplied; false avoids thread ownership. A
            // successful handle is exclusively transferred to this RAII owner.
            let result = unsafe { CreateMutexW(None, false, PCWSTR(wide.as_ptr())) };
            match result {
                Ok(handle) => {
                    // SAFETY: reads this thread's last-error immediately after
                    // CreateMutexW; no intervening native call can overwrite it.
                    let already_exists = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
                    let owner = Self(handle);
                    if already_exists {
                        InstanceOutcome::AlreadyOwned(owner)
                    } else {
                        InstanceOutcome::Acquired(owner)
                    }
                }
                Err(error) => InstanceOutcome::Failed(error),
            }
        }
    }

    impl Drop for InstanceMutex {
        fn drop(&mut self) {
            // SAFETY: this is the unique owner of a valid CreateMutexW handle.
            // Drop runs once; no borrowed handle or thread ownership is released.
            let _ = unsafe { CloseHandle(self.0) };
        }
    }

    /// Reads the current process's session without opening another process.
    ///
    /// # Errors
    /// Returns the native error if Windows cannot resolve the session.
    pub fn current_session_id() -> windows::core::Result<u32> {
        // SAFETY: GetCurrentProcessId has no pointer or ownership preconditions.
        let process_id = unsafe { GetCurrentProcessId() };
        let mut session_id = 0;
        // SAFETY: session_id is writable for the synchronous call; process_id
        // identifies the current process. No handle or thread affinity is involved.
        unsafe { ProcessIdToSessionId(process_id, &mut session_id)? };
        Ok(session_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instance_name_is_bounded_and_session_scoped() {
        let name = InstanceName::new(42, "synthetic-user_1").unwrap();
        assert_eq!(name.as_str(), r"Local\Drape.App.v1.42.synthetic-user_1");
        assert_eq!(name, InstanceName::new(42, "synthetic-user_1").unwrap());
        assert_ne!(name, InstanceName::new(43, "synthetic-user_1").unwrap());
        assert_ne!(name, InstanceName::new(42, "synthetic-user_2").unwrap());
        let longest = InstanceName::new(u32::MAX, &"a".repeat(MAX_USER_KEY_BYTES)).unwrap();
        assert!(longest.as_str().encode_utf16().count() < 260);
        assert!(InstanceName::new(0, "a.Z-9_0").is_ok());
        assert_ne!(
            InstanceName::new(1, "2.a").unwrap(),
            InstanceName::new(12, "a").unwrap()
        );
    }

    #[test]
    fn invalid_name_inputs_are_rejected() {
        assert_eq!(InstanceName::new(0, ""), Err(NameError::Empty));
        assert_eq!(
            InstanceName::new(0, &"a".repeat(MAX_USER_KEY_BYTES + 1)),
            Err(NameError::TooLong)
        );
        for key in [
            "a\\b", "a/b", "a\0b", "a b", "a\nb", "a:b", "*", "?", "é", "用户",
        ] {
            assert_eq!(
                InstanceName::new(0, key),
                Err(NameError::InvalidCharacter),
                "{key:?}"
            );
        }
    }

    #[cfg(windows)]
    fn unique_test_name() -> InstanceName {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        InstanceName::new(
            current_session_id().unwrap(),
            &format!(
                "test-{}-{nonce}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ),
        )
        .unwrap()
    }

    #[cfg(windows)]
    fn acquired(name: &InstanceName) -> InstanceMutex {
        match InstanceMutex::create(name) {
            InstanceOutcome::Acquired(owner) => owner,
            other => panic!("expected Acquired: {other:?}"),
        }
    }

    #[cfg(windows)]
    #[test]
    fn second_owner_observes_already_owned() {
        let name = unique_test_name();
        let first = acquired(&name);
        let second = match InstanceMutex::create(&name) {
            InstanceOutcome::AlreadyOwned(owner) => owner,
            other => panic!("expected AlreadyOwned: {other:?}"),
        };
        drop(first);
        let third = match InstanceMutex::create(&name) {
            InstanceOutcome::AlreadyOwned(owner) => owner,
            other => panic!("existing second handle must retain name: {other:?}"),
        };
        drop(third);
        drop(second);
        drop(acquired(&name));
    }

    #[cfg(windows)]
    #[test]
    fn dropping_owner_releases_name() {
        let name = unique_test_name();
        drop(acquired(&name));
        drop(acquired(&name));
    }
}
