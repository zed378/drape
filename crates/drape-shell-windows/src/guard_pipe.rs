//! Bounded App/Guard pipe transport.
//!
//! Synchronous I/O has no deadline: callers must arrange cancellation and T_IPC
//! enforcement before production use. Names and ACLs are not peer authentication.

use crate::guard_ipc::{self, Message};
use std::io::{self, Read, Write};

const HEADER_LEN: usize = 12;

/// A bounded local name, never an arbitrary path supplied to CreateFileW.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PipeName(String);

impl PipeName {
    /// Hashes an app-scoped opaque ASCII key; the hash is not a secret or credential.
    ///
    /// # Errors
    /// Rejects empty, oversized or non-allowlisted keys before allocating a name.
    pub fn new(session_id: u32, user_key: &str) -> io::Result<Self> {
        if user_key.is_empty()
            || user_key.len() > 128
            || !user_key
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid pipe key",
            ));
        }
        // Fixed FNV-1a keeps independently started processes on the same name.
        let hash = user_key.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, b| {
            (hash ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
        });
        Ok(Self(format!(
            r"\\.\pipe\Drape.Guard.{session_id}.{hash:016x}"
        )))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Reads one frame at a time without consuming the next frame's bytes.
pub struct FrameReader<R>(R);

impl<R: Read> FrameReader<R> {
    pub fn new(reader: R) -> Self {
        Self(reader)
    }

    /// # Errors
    /// Returns stream errors, UnexpectedEof on truncation, or InvalidData for
    /// oversized/invalid frames. After an error, discard the connection.
    pub fn read_frame(&mut self) -> io::Result<Message> {
        let mut frame = [0; HEADER_LEN + guard_ipc::MAX_FRAME_BODY];
        self.0.read_exact(&mut frame[..HEADER_LEN])?;
        let length = u32::from_le_bytes(frame[8..12].try_into().expect("fixed header")) as usize;
        if length > guard_ipc::MAX_FRAME_BODY {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "oversized frame",
            ));
        }
        self.0
            .read_exact(&mut frame[HEADER_LEN..HEADER_LEN + length])?;
        guard_ipc::decode(&frame[..HEADER_LEN + length])
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, format!("{error:?}")))
    }
}

/// Writes exactly one encoded command. A successful write is not an acknowledgement.
///
/// # Errors
/// Returns the underlying stream write error; partial writes require disconnect.
pub fn write_frame(writer: &mut impl Write, message: &Message) -> io::Result<()> {
    writer.write_all(&guard_ipc::encode(message))
}

#[cfg(windows)]
pub use native::{GuardPipeClient, GuardPipeConnection, GuardPipeServer};

#[cfg(windows)]
#[allow(unsafe_code)]
mod native {
    use super::{PipeName, Read, Write, io};
    use windows::Win32::Foundation::{
        CloseHandle, ERROR_BROKEN_PIPE, ERROR_PIPE_CONNECTED, HANDLE, HLOCAL, LocalFree,
    };
    use windows::Win32::Security::Authorization::{
        ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
        SDDL_REVISION_1,
    };
    use windows::Win32::Security::{
        GetTokenInformation, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER,
        TokenUser,
    };
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_GENERIC_READ,
        FILE_GENERIC_WRITE, FILE_SHARE_MODE, OPEN_EXISTING, PIPE_ACCESS_DUPLEX, ReadFile,
        WriteFile,
    };
    use windows::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, GetNamedPipeClientProcessId,
        PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT,
    };
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    use windows::core::{PCWSTR, PWSTR};

    struct OwnedHandle(HANDLE);
    impl Drop for OwnedHandle {
        fn drop(&mut self) {
            // SAFETY: exclusively owns a successful native handle, never a borrowed or pseudo handle.
            let _ = unsafe { CloseHandle(self.0) };
        }
    }

    struct LocalAllocation(HLOCAL);
    impl Drop for LocalAllocation {
        fn drop(&mut self) {
            // SAFETY: each conversion returns one LocalAlloc allocation, owned once until this drop.
            let _ = unsafe { LocalFree(Some(self.0)) };
        }
    }

    fn wide(value: &str) -> Vec<u16> {
        value.encode_utf16().chain(Some(0)).collect()
    }

    fn native_error(error: windows::core::Error) -> io::Error {
        io::Error::from_raw_os_error(error.code().0 & 0xffff)
    }

    fn owner_security() -> windows::core::Result<LocalAllocation> {
        let mut token = HANDLE::default();
        // SAFETY: borrows the current-process pseudo handle only for this call;
        // token is writable and receives a separate owned query-only token handle.
        unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token)? };
        let token = OwnedHandle(token);
        // TOKEN_USER plus the maximum Windows SID fit within this aligned buffer.
        let mut buffer = [0_usize; 128];
        let mut returned = 0;
        // SAFETY: buffer is aligned and writable for its byte size, token remains
        // owned and live; GetTokenInformation completes before any buffer is read.
        unsafe {
            GetTokenInformation(
                token.0,
                TokenUser,
                Some(buffer.as_mut_ptr().cast()),
                std::mem::size_of_val(&buffer) as u32,
                &mut returned,
            )?
        };
        // SAFETY: successful TokenUser output starts with TOKEN_USER, aligned by
        // the usize buffer; its SID storage remains live throughout conversion.
        let user = unsafe { &*buffer.as_ptr().cast::<TOKEN_USER>() };
        let mut sid = PWSTR::null();
        // SAFETY: user SID comes from the successful token query; sid is writable
        // and receives a separately owned LocalAlloc UTF-16 string.
        unsafe { ConvertSidToStringSidW(user.User.Sid, &mut sid)? };
        let sid_owner = LocalAllocation(HLOCAL(sid.0.cast()));
        // SAFETY: conversion produced a terminated UTF-16 string; sid_owner
        // retains its allocation for this copy and frees it on every exit path.
        let sid_text = unsafe { sid.to_string()? };
        let sddl = wide(&format!("O:{sid_text}D:P(A;;GA;;;{sid_text})"));
        let mut descriptor = PSECURITY_DESCRIPTOR::default();
        // SAFETY: terminated SDDL stays live for the call; descriptor receives
        // a separately owned self-relative descriptor, freed with LocalFree.
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                PCWSTR(sddl.as_ptr()),
                SDDL_REVISION_1,
                &mut descriptor,
                None,
            )?
        };
        drop(sid_owner);
        Ok(LocalAllocation(HLOCAL(descriptor.0)))
    }

    /// Owns a single local first-instance server; no connection is authenticated.
    pub struct GuardPipeServer {
        connection: GuardPipeConnection,
    }

    impl GuardPipeServer {
        /// # Errors
        /// Fails closed if owner security or exclusive pipe creation fails.
        pub fn create(name: &PipeName) -> io::Result<Self> {
            let descriptor = owner_security().map_err(native_error)?;
            let attributes = SECURITY_ATTRIBUTES {
                nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
                lpSecurityDescriptor: descriptor.0.0,
                bInheritHandle: false.into(),
            };
            let name = wide(name.as_str());
            // SAFETY: name and security descriptor remain live for this call;
            // the returned non-inheritable handle is exclusively RAII-owned.
            let handle = unsafe {
                CreateNamedPipeW(
                    PCWSTR(name.as_ptr()),
                    PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
                    PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                    1,
                    76,
                    76,
                    0,
                    Some(&attributes),
                )
            };
            if handle.is_invalid() {
                return Err(io::Error::last_os_error());
            }
            Ok(Self {
                connection: GuardPipeConnection {
                    handle: OwnedHandle(handle),
                    server: true,
                },
            })
        }

        /// Blocks until a client connects. Caller must enforce the IPC deadline.
        ///
        /// # Errors
        /// Returns connection errors; the unaccepted server is closed on failure.
        pub fn accept(self) -> io::Result<GuardPipeConnection> {
            // SAFETY: exclusively borrows this live server handle for synchronous
            // connection; no OVERLAPPED storage or native callback is involved.
            if let Err(error) = unsafe { ConnectNamedPipe(self.connection.handle.0, None) } {
                if error.code() != ERROR_PIPE_CONNECTED.to_hresult() {
                    return Err(native_error(error));
                }
            }
            Ok(self.connection)
        }
    }

    pub struct GuardPipeClient;
    impl GuardPipeClient {
        /// Connects once, with no retry and no arbitrary path or PID input.
        ///
        /// # Errors
        /// Returns a native connection error, including absent/busy servers.
        pub fn connect(name: &PipeName) -> io::Result<GuardPipeConnection> {
            let name = wide(name.as_str());
            // SAFETY: validated terminated name lives through this call; no
            // borrowed template/security pointer is passed. Owns the new handle.
            let handle = unsafe {
                CreateFileW(
                    PCWSTR(name.as_ptr()),
                    (FILE_GENERIC_READ | FILE_GENERIC_WRITE).0,
                    FILE_SHARE_MODE(0),
                    None,
                    OPEN_EXISTING,
                    FILE_ATTRIBUTE_NORMAL,
                    None,
                )
            }
            .map_err(native_error)?;
            Ok(GuardPipeConnection {
                handle: OwnedHandle(handle),
                server: false,
            })
        }
    }

    /// Owns one synchronous pipe endpoint; raw handles never escape.
    pub struct GuardPipeConnection {
        handle: OwnedHandle,
        server: bool,
    }

    impl GuardPipeConnection {
        /// A claim to validate against a live process handle and its principal,
        /// session incarnation and identity before accepting readiness or waiting
        /// for process death. This PID alone is not proof or wait authority.
        ///
        /// # Errors
        /// Rejects client endpoints and returns native peer-query failures.
        pub fn peer_process_id(&self) -> io::Result<u32> {
            if !self.server {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "server endpoint required",
                ));
            }
            let mut pid = 0;
            // SAFETY: live server pipe is borrowed for this synchronous query;
            // pid is writable and no process handle is opened or retained.
            unsafe { GetNamedPipeClientProcessId(self.handle.0, &mut pid) }
                .map_err(native_error)?;
            Ok(pid)
        }
    }

    impl Read for GuardPipeConnection {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            if buffer.is_empty() {
                return Ok(0);
            }
            let length = buffer.len().min(u32::MAX as usize);
            let mut read = 0;
            // SAFETY: owns a live synchronous endpoint; the bounded mutable
            // slice and count remain valid and exclusive throughout the call.
            match unsafe {
                ReadFile(
                    self.handle.0,
                    Some(&mut buffer[..length]),
                    Some(&mut read),
                    None,
                )
            } {
                Ok(()) => Ok(read as usize),
                Err(error) if error.code() == ERROR_BROKEN_PIPE.to_hresult() => Ok(0),
                Err(error) => Err(native_error(error)),
            }
        }
    }

    impl Write for GuardPipeConnection {
        fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
            if buffer.is_empty() {
                return Ok(0);
            }
            let length = buffer.len().min(u32::MAX as usize);
            let mut written = 0;
            // SAFETY: owns a live synchronous endpoint; the bounded immutable
            // slice and writable count stay live until the call completes.
            unsafe {
                WriteFile(
                    self.handle.0,
                    Some(&buffer[..length]),
                    Some(&mut written),
                    None,
                )
            }
            .map_err(native_error)?;
            Ok(written as usize)
        }

        fn flush(&mut self) -> io::Result<()> {
            // No userspace buffering. FlushFileBuffers would wait for the peer
            // to consume data; protocol acknowledgements establish consumption.
            Ok(())
        }
    }

    impl Drop for GuardPipeConnection {
        fn drop(&mut self) {
            if self.server {
                // SAFETY: owns this server endpoint exclusively; no pending I/O
                // borrows exist at drop. Never disconnects a client-side handle.
                let _ = unsafe { DisconnectNamedPipe(self.handle.0) };
            }
            // OwnedHandle closes once after disconnection, including error paths.
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guard_ipc::{self, Message};
    use std::io::{self, Cursor, Read};

    fn message() -> Message {
        Message::Heartbeat {
            generation: 7,
            sequence: 9,
        }
    }

    #[test]
    fn pipe_name_contains_no_clear_text_user_key() {
        let key = "synthetic-user_42";
        let name = PipeName::new(42, key).unwrap();
        assert!(name.as_str().starts_with(r"\\.\pipe\Drape.Guard.42."));
        assert!(!name.as_str().contains(key));
        assert!(name.as_str().is_ascii());
        assert_eq!(name, PipeName::new(42, key).unwrap());
        assert_ne!(name, PipeName::new(43, key).unwrap());
        assert_ne!(name, PipeName::new(42, "different-key").unwrap());
        assert!(
            PipeName::new(u32::MAX, &"a".repeat(128))
                .unwrap()
                .as_str()
                .len()
                < 100
        );
        for key in ["", "a/b", "a\\b", "a\0b", "non-ascii-\u{e9}"] {
            assert!(PipeName::new(0, key).is_err());
        }
        assert!(PipeName::new(0, &"a".repeat(129)).is_err());
    }

    #[test]
    fn reader_rejects_oversized_length_before_allocating() {
        struct HeaderOnly(Cursor<Vec<u8>>);
        impl Read for HeaderOnly {
            fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
                assert!(self.0.position() < 12, "oversized body must never be read");
                self.0.read(out)
            }
        }
        let mut header = guard_ipc::encode(&message())[..12].to_vec();
        header[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
        let error = FrameReader::new(HeaderOnly(Cursor::new(header)))
            .read_frame()
            .unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    }

    #[test]
    fn reader_rejects_truncated_header_and_body() {
        let frame = guard_ipc::encode(&message());
        for end in 0..frame.len() {
            let error = FrameReader::new(&frame[..end]).read_frame().unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::UnexpectedEof, "length {end}");
        }
    }

    #[test]
    fn frames_round_trip_through_in_memory_stream() {
        let messages = [
            Message::Arm {
                generation: 1,
                transaction: 2,
                challenge: [3; 16],
            },
            Message::ReadyAck {
                generation: 1,
                challenge: [3; 16],
            },
            message(),
            Message::Disarm {
                generation: 1,
                transaction: 2,
                sequence: 3,
            },
            Message::DisarmAck {
                generation: 1,
                transaction: 2,
                sequence: 3,
            },
            Message::RestoreNow {
                generation: 1,
                sequence: 4,
            },
        ];
        let mut stream = Vec::new();
        for message in &messages {
            write_frame(&mut stream, message).unwrap();
        }
        let mut reader = FrameReader::new(Cursor::new(stream));
        for message in messages {
            assert_eq!(reader.read_frame().unwrap(), message);
        }
        let mut bad = guard_ipc::encode(&message());
        bad[4] = 2;
        assert_eq!(
            FrameReader::new(&bad[..]).read_frame().unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
    }

    #[cfg(windows)]
    #[test]
    fn windows_pipe_round_trips_one_frame_in_process() {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let name = PipeName::new(0, &format!("test-{}-{nonce}", std::process::id())).unwrap();
        let server = GuardPipeServer::create(&name).unwrap();
        let client = std::thread::spawn(move || {
            let mut connection = GuardPipeClient::connect(&name).unwrap();
            write_frame(&mut connection, &message()).unwrap();
            assert_eq!(
                FrameReader::new(&mut connection).read_frame().unwrap(),
                message()
            );
        });
        let mut connection = server.accept().unwrap();
        assert_eq!(connection.peer_process_id().unwrap(), std::process::id());
        assert_eq!(
            FrameReader::new(&mut connection).read_frame().unwrap(),
            message()
        );
        write_frame(&mut connection, &message()).unwrap();
        client.join().unwrap();
    }
}
