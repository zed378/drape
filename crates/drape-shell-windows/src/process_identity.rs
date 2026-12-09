#![cfg_attr(not(test), allow(dead_code))]
// R0-05: the app/Guard wiring will consume process identity after this task.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProcessIdentity {
    pub pid: u32,
    pub session_id: u32,
    pub creation_time: u64,
}

impl ProcessIdentity {
    pub const fn new(pid: u32, session_id: u32, creation_time: u64) -> Option<Self> {
        if pid == 0 || creation_time == 0 {
            None
        } else {
            Some(Self {
                pid,
                session_id,
                creation_time,
            })
        }
    }

    pub const fn is_valid(&self) -> bool {
        self.pid != 0 && self.creation_time != 0
    }

    pub const fn matches(&self, other: &Self) -> bool {
        self.is_valid()
            && other.is_valid()
            && self.pid == other.pid
            && self.session_id == other.session_id
            && self.creation_time == other.creation_time
    }
}

#[cfg(windows)]
pub use native::{IdentityError, ProcessHandle, WaitOutcome};

#[cfg(windows)]
#[allow(unsafe_code)]
mod native {
    use super::ProcessIdentity;
    use windows::Win32::Foundation::{
        CloseHandle, ERROR_INVALID_PARAMETER, FILETIME, HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT,
    };
    use windows::Win32::Security::{
        EqualSid, GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser,
    };
    use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
    use windows::Win32::System::Threading::{
        GetCurrentProcess, GetCurrentProcessId, GetProcessTimes, OpenProcess, OpenProcessToken,
        PROCESS_ACCESS_RIGHTS, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
        WaitForSingleObject,
    };

    #[derive(Debug, Clone, Copy, Eq, PartialEq)]
    pub enum IdentityError {
        NotFound,
        Mismatch,
        Access,
    }

    #[derive(Debug, Clone, Copy, Eq, PartialEq)]
    pub enum WaitOutcome {
        Exited,
        TimedOut,
    }

    /// Owns a query/synchronization process handle; waiting always uses this handle.
    pub struct ProcessHandle {
        handle: OwnedHandle,
        identity: ProcessIdentity,
    }

    impl ProcessHandle {
        pub fn current() -> Result<Self, IdentityError> {
            Self::open_validated(&Self::identity_from_handle(
                // SAFETY: the pseudo handle is borrowed only for this synchronous query.
                unsafe { GetCurrentProcess() },
                // SAFETY: GetCurrentProcessId has no pointer or ownership preconditions.
                unsafe { GetCurrentProcessId() },
            )?)
        }

        pub fn open_validated(expected: &ProcessIdentity) -> Result<Self, IdentityError> {
            if !expected.is_valid() {
                return Err(IdentityError::Mismatch);
            }
            let access =
                PROCESS_ACCESS_RIGHTS(PROCESS_QUERY_LIMITED_INFORMATION.0 | PROCESS_SYNCHRONIZE.0);
            // SAFETY: expected PID is a scalar; the returned handle is owned by ProcessHandle.
            let handle =
                unsafe { OpenProcess(access, false, expected.pid) }.map_err(map_open_error)?;
            let handle = OwnedHandle(handle);
            let actual = Self::identity_from_handle(handle.0, expected.pid)?;
            if !actual.matches(expected) {
                return Err(IdentityError::Mismatch);
            }
            Ok(Self {
                handle,
                identity: actual,
            })
        }

        fn identity_from_handle(
            handle: HANDLE,
            pid: u32,
        ) -> Result<ProcessIdentity, IdentityError> {
            let mut creation = FILETIME::default();
            let mut exit = FILETIME::default();
            let mut kernel = FILETIME::default();
            let mut user = FILETIME::default();
            // SAFETY: all FILETIME pointers are writable and live for the synchronous call;
            // handle is either a borrowed current-process pseudo handle or an owned handle.
            unsafe { GetProcessTimes(handle, &mut creation, &mut exit, &mut kernel, &mut user) }
                .map_err(map_native_error)?;
            let mut session_id = 0;
            // SAFETY: session_id is writable and the PID is the process associated with handle.
            unsafe { ProcessIdToSessionId(pid, &mut session_id) }.map_err(map_native_error)?;
            let creation_time =
                (u64::from(creation.dwHighDateTime) << 32) | u64::from(creation.dwLowDateTime);
            ProcessIdentity::new(pid, session_id, creation_time).ok_or(IdentityError::Mismatch)
        }

        pub fn identity(&self) -> Result<ProcessIdentity, IdentityError> {
            Ok(self.identity)
        }

        /// A failed wait never establishes process death. u32::MAX is rejected
        /// because Windows interprets it as an infinite wait.
        pub fn wait(&self, timeout_ms: u32) -> Result<WaitOutcome, IdentityError> {
            if timeout_ms == u32::MAX {
                return Err(IdentityError::Access);
            }
            // SAFETY: borrowed owned handle remains live for the synchronous wait.
            match unsafe { WaitForSingleObject(self.handle.0, timeout_ms) } {
                WAIT_OBJECT_0 => Ok(WaitOutcome::Exited),
                WAIT_TIMEOUT => Ok(WaitOutcome::TimedOut),
                _ => Err(IdentityError::Access),
            }
        }

        pub fn same_user_as_current(&self) -> Result<bool, IdentityError> {
            let target = token_user(self.handle.0)?;
            // SAFETY: current-process pseudo handle is borrowed only during token opening.
            let current = token_user(unsafe { GetCurrentProcess() })?;
            // SAFETY: both SID pointers refer to live TOKEN_USER buffers retained by the values.
            Ok(unsafe { EqualSid(target.sid(), current.sid()) }.is_ok())
        }
    }

    // TOKEN_USER and the maximum Windows SID fit in this aligned bounded buffer.
    struct TokenUserBuffer([usize; 128]);
    impl TokenUserBuffer {
        fn sid(&self) -> windows::Win32::Security::PSID {
            // SAFETY: buffer was filled by GetTokenInformation(TokenUser), whose first
            // field is TOKEN_USER and whose allocation remains live for this borrow.
            unsafe { (*self.0.as_ptr().cast::<TOKEN_USER>()).User.Sid }
        }
    }

    struct OwnedHandle(HANDLE);
    impl Drop for OwnedHandle {
        fn drop(&mut self) {
            // SAFETY: owns one successful OpenProcess/OpenProcessToken handle, never a pseudo handle.
            let _ = unsafe { CloseHandle(self.0) };
        }
    }

    fn token_user(process: HANDLE) -> Result<TokenUserBuffer, IdentityError> {
        let mut token = HANDLE::default();
        // SAFETY: process is a borrowed live process handle; token receives a new owned handle.
        unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) }.map_err(map_native_error)?;
        let token = OwnedHandle(token);
        let mut length = 0;
        let mut buffer = TokenUserBuffer([0; 128]);
        // SAFETY: usize storage is aligned for TOKEN_USER and writable for the
        // supplied size. The query-only token owner remains live until completion.
        unsafe {
            GetTokenInformation(
                token.0,
                TokenUser,
                Some(buffer.0.as_mut_ptr().cast()),
                std::mem::size_of_val(&buffer.0) as u32,
                &mut length,
            )
        }
        .map_err(map_native_error)?;
        Ok(buffer)
    }

    fn map_open_error(error: windows::core::Error) -> IdentityError {
        if error.code() == ERROR_INVALID_PARAMETER.to_hresult() {
            IdentityError::NotFound
        } else {
            IdentityError::Access
        }
    }

    fn map_native_error(_error: windows::core::Error) -> IdentityError {
        IdentityError::Access
    }
}

#[cfg(test)]
mod tests {
    use super::ProcessIdentity;

    #[test]
    fn identity_requires_pid_session_and_creation_time() {
        let identity = ProcessIdentity::new(42, 7, 99).expect("valid identity");
        assert!(identity.matches(&ProcessIdentity::new(42, 7, 99).unwrap()));
        assert!(!identity.matches(&ProcessIdentity::new(43, 7, 99).unwrap()));
        assert!(!identity.matches(&ProcessIdentity::new(42, 8, 99).unwrap()));
        assert!(!identity.matches(&ProcessIdentity::new(42, 7, 100).unwrap()));
    }

    #[test]
    fn zero_pid_or_creation_time_is_invalid() {
        assert!(ProcessIdentity::new(0, 1, 2).is_none());
        assert!(ProcessIdentity::new(1, 1, 0).is_none());
        for invalid in [
            ProcessIdentity {
                pid: 0,
                session_id: 1,
                creation_time: 2,
            },
            ProcessIdentity {
                pid: 1,
                session_id: 1,
                creation_time: 0,
            },
        ] {
            assert!(!invalid.is_valid());
            assert!(!invalid.matches(&invalid));
        }
    }

    #[cfg(windows)]
    #[test]
    fn current_process_identity_is_stable() {
        let handle = super::ProcessHandle::current().unwrap();
        assert_eq!(handle.wait(0), Ok(super::WaitOutcome::TimedOut));
        assert!(handle.wait(u32::MAX).is_err());
        let first = super::native::ProcessHandle::current()
            .unwrap()
            .identity()
            .unwrap();
        let second = super::native::ProcessHandle::current()
            .unwrap()
            .identity()
            .unwrap();
        assert_eq!(first, second);
    }

    #[cfg(windows)]
    #[test]
    fn validated_open_rejects_mismatched_creation_time() {
        let current = super::native::ProcessHandle::current()
            .unwrap()
            .identity()
            .unwrap();
        let mismatched = ProcessIdentity {
            creation_time: current.creation_time + 1,
            ..current
        };
        assert!(matches!(
            super::native::ProcessHandle::open_validated(&mismatched),
            Err(super::native::IdentityError::Mismatch)
        ));
    }

    #[cfg(windows)]
    #[test]
    fn current_process_is_same_user() {
        assert!(
            super::native::ProcessHandle::current()
                .unwrap()
                .same_user_as_current()
                .unwrap()
        );
    }
}
