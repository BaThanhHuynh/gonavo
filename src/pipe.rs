use std::fs::File;
use std::io;
use std::mem::size_of;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{
    ERROR_BROKEN_PIPE, ERROR_FILE_NOT_FOUND, ERROR_IO_PENDING, ERROR_NO_DATA,
    ERROR_OPERATION_ABORTED, ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED, ERROR_PIPE_NOT_CONNECTED,
    HANDLE, INVALID_HANDLE_VALUE, LocalFree, WAIT_OBJECT_0,
};
use windows_sys::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, GetSecurityInfo, SE_KERNEL_OBJECT,
};
use windows_sys::Win32::Security::{
    GetTokenInformation, IsWellKnownSid, OWNER_SECURITY_INFORMATION, RevertToSelf,
    SECURITY_ATTRIBUTES, SecurityImpersonation, TOKEN_INFORMATION_CLASS, TOKEN_QUERY,
    TokenElevation, TokenImpersonationLevel, TokenSessionId, WinBuiltinAdministratorsSid,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED, FILE_GENERIC_READ,
    FILE_WRITE_DATA, OPEN_EXISTING, PIPE_ACCESS_DUPLEX, ReadFile, SECURITY_EFFECTIVE_ONLY,
    SECURITY_IMPERSONATION, SECURITY_SQOS_PRESENT, WriteFile,
};
use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, GetNamedPipeClientSessionId,
    ImpersonateNamedPipeClient, PIPE_REJECT_REMOTE_CLIENTS, WaitNamedPipeW,
};
use windows_sys::Win32::System::Threading::{
    CreateEventW, GetCurrentProcess, GetCurrentThread, INFINITE, OpenProcessToken, OpenThreadToken,
    WaitForSingleObject,
};

pub const REQUEST_LIMIT: usize = 4096;
pub const RESPONSE_LIMIT: usize = 1024 * 1024;
pub const IO_TIMEOUT: Duration = Duration::from_secs(4);
const PIPE_BUFFER: u32 = 256 * 1024;
const CLIENT_ACCESS: u32 = FILE_GENERIC_READ | FILE_WRITE_DATA;

const PIPE_NAME: &str = r"\\.\pipe\Gonavo-v2";

pub struct Endpoint {
    name: Vec<u16>,
}

struct LocalMemory(*mut std::ffi::c_void);

impl Drop for LocalMemory {
    fn drop(&mut self) {
        unsafe { LocalFree(self.0) };
    }
}

pub struct Impersonation;

impl Drop for Impersonation {
    fn drop(&mut self) {
        if unsafe { RevertToSelf() } == 0 {
            std::process::abort();
        }
    }
}

pub struct Pipe {
    handle: OwnedHandle,
    event: OwnedHandle,
}

pub struct Server(Pipe);

impl Pipe {
    fn new(handle: HANDLE) -> io::Result<Self> {
        if handle == INVALID_HANDLE_VALUE || handle.is_null() {
            return Err(io::Error::last_os_error());
        }
        let handle = unsafe { OwnedHandle::from_raw_handle(handle) };
        let event = unsafe { CreateEventW(null(), 1, 0, null()) };
        if event.is_null() {
            return Err(io::Error::last_os_error());
        }
        Ok(Self {
            handle,
            event: unsafe { OwnedHandle::from_raw_handle(event) },
        })
    }

    fn raw(&self) -> HANDLE {
        self.handle.as_raw_handle()
    }

    fn overlapped(&self) -> OVERLAPPED {
        OVERLAPPED {
            hEvent: self.event.as_raw_handle(),
            ..Default::default()
        }
    }

    fn finish(
        &self,
        overlapped: &mut OVERLAPPED,
        started: i32,
        deadline: Option<Instant>,
    ) -> io::Result<usize> {
        let mut moved = 0;
        if started == 0 {
            let error = io::Error::last_os_error();
            if error.raw_os_error() != Some(ERROR_IO_PENDING as i32) {
                return Err(error);
            }
            let wait = deadline.map_or(INFINITE, |deadline| {
                deadline
                    .saturating_duration_since(Instant::now())
                    .as_millis()
                    .min(u128::from(INFINITE - 1)) as u32
            });
            if unsafe { WaitForSingleObject(self.event.as_raw_handle(), wait) } != WAIT_OBJECT_0 {
                unsafe { CancelIoEx(self.raw(), overlapped) };
                return match check(unsafe {
                    GetOverlappedResult(self.raw(), overlapped, &mut moved, 1)
                }) {
                    Ok(()) => Ok(moved as usize),
                    Err(error) if error.raw_os_error() == Some(ERROR_OPERATION_ABORTED as i32) => {
                        Err(timed_out())
                    }
                    Err(error) => Err(error),
                };
            }
        }
        check(unsafe { GetOverlappedResult(self.raw(), overlapped, &mut moved, 0) })?;
        Ok(moved as usize)
    }

    fn read(&self, buffer: &mut [u8], deadline: Instant) -> io::Result<usize> {
        let mut overlapped = self.overlapped();
        let len = buffer.len().min(u32::MAX as usize) as u32;
        let started = unsafe {
            ReadFile(
                self.raw(),
                buffer.as_mut_ptr(),
                len,
                null_mut(),
                &mut overlapped,
            )
        };
        self.finish(&mut overlapped, started, Some(deadline))
    }

    fn write(&self, buffer: &[u8], deadline: Instant) -> io::Result<usize> {
        let mut overlapped = self.overlapped();
        let len = buffer.len().min(u32::MAX as usize) as u32;
        let started = unsafe {
            WriteFile(
                self.raw(),
                buffer.as_ptr(),
                len,
                null_mut(),
                &mut overlapped,
            )
        };
        self.finish(&mut overlapped, started, Some(deadline))
    }
}

pub fn process_elevated() -> io::Result<bool> {
    let mut token = null_mut();
    check(unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) })?;
    let token = unsafe { OwnedHandle::from_raw_handle(token) };
    Ok(token_value(token.as_raw_handle(), TokenElevation)? != 0)
}

impl Default for Endpoint {
    fn default() -> Self {
        Self::new()
    }
}

impl Endpoint {
    pub fn new() -> Self {
        Self {
            name: wide(PIPE_NAME),
        }
    }

    pub(crate) fn media() -> Self {
        Self {
            name: wide(r"\\.\pipe\Gonavo-media-v1"),
        }
    }

    pub fn listen(&self) -> io::Result<Server> {
        if !process_elevated()? {
            return Err(io::Error::from_raw_os_error(5));
        }
        let sddl = wide(&format!(
            "O:BAG:BAD:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;0x{CLIENT_ACCESS:x};;;IU)S:(ML;;NW;;;ME)"
        ));
        let mut descriptor = LocalMemory(null_mut());
        check(unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                sddl.as_ptr(),
                1,
                &mut descriptor.0,
                null_mut(),
            )
        })?;
        let attributes = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor.0,
            bInheritHandle: 0,
        };
        let handle = unsafe {
            CreateNamedPipeW(
                self.name.as_ptr(),
                PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE | FILE_FLAG_OVERLAPPED,
                PIPE_REJECT_REMOTE_CLIENTS,
                1,
                PIPE_BUFFER,
                REQUEST_LIMIT as u32 + 4,
                0,
                &attributes,
            )
        };
        Pipe::new(handle).map(Server)
    }

    pub fn connect(&self) -> io::Result<Pipe> {
        let deadline = Instant::now() + IO_TIMEOUT;
        loop {
            let pipe = Pipe::new(unsafe {
                CreateFileW(
                    self.name.as_ptr(),
                    CLIENT_ACCESS,
                    0,
                    null(),
                    OPEN_EXISTING,
                    SECURITY_SQOS_PRESENT
                        | SECURITY_IMPERSONATION
                        | SECURITY_EFFECTIVE_ONLY
                        | FILE_FLAG_OVERLAPPED,
                    null_mut(),
                )
            });
            match pipe {
                Ok(pipe) => {
                    check_server_owner(pipe.raw())?;
                    return Ok(pipe);
                }
                Err(error) if error.raw_os_error() == Some(ERROR_PIPE_BUSY as i32) => {
                    let remaining = deadline.saturating_duration_since(Instant::now());
                    if remaining.is_zero() {
                        return Err(io::Error::new(
                            io::ErrorKind::TimedOut,
                            "Dịch vụ Gonavo đang bận",
                        ));
                    }
                    check(unsafe {
                        WaitNamedPipeW(self.name.as_ptr(), remaining.as_millis().max(1) as u32)
                    })?;
                }
                Err(error) if error.raw_os_error() == Some(ERROR_FILE_NOT_FOUND as i32) => {
                    return Err(io::Error::new(
                        io::ErrorKind::NotFound,
                        "Dịch vụ Gonavo chưa chạy",
                    ));
                }
                Err(error) => return Err(error),
            }
        }
    }

    pub fn impersonate(&self, pipe: &Pipe) -> io::Result<Impersonation> {
        let handle = pipe.raw();
        let mut session = 0;
        check(unsafe { GetNamedPipeClientSessionId(handle, &mut session) })?;
        check(unsafe { ImpersonateNamedPipeClient(handle) })?;
        let context = Impersonation;
        let mut token = null_mut();
        check(unsafe { OpenThreadToken(GetCurrentThread(), TOKEN_QUERY, 1, &mut token) })?;
        let token = unsafe { OwnedHandle::from_raw_handle(token) };
        let handle = token.as_raw_handle();
        if token_value(handle, TokenImpersonationLevel)? < SecurityImpersonation as u32
            || token_value(handle, TokenSessionId)? != session
        {
            return Err(denied());
        }
        Ok(context)
    }
}

impl Server {
    pub fn accept(&mut self, handle: impl FnOnce(&mut Pipe) -> io::Result<()>) -> io::Result<()> {
        let pipe = self.0.raw();
        let mut overlapped = self.0.overlapped();
        let started = unsafe { ConnectNamedPipe(pipe, &mut overlapped) };
        if let Err(error) = self.0.finish(&mut overlapped, started, None) {
            match error.raw_os_error().map(|code| code as u32) {
                Some(ERROR_NO_DATA | ERROR_BROKEN_PIPE) => return disconnect(pipe),
                Some(ERROR_PIPE_CONNECTED) => {}
                _ => return Err(error),
            }
        }
        let _ = handle(&mut self.0);
        disconnect(pipe)
    }
}

fn disconnect(pipe: HANDLE) -> io::Result<()> {
    match check(unsafe { DisconnectNamedPipe(pipe) }) {
        Err(error) if error.raw_os_error() == Some(ERROR_PIPE_NOT_CONNECTED as i32) => Ok(()),
        result => result,
    }
}

fn check_server_owner(pipe: HANDLE) -> io::Result<()> {
    let mut descriptor = LocalMemory(null_mut());
    let mut owner = null_mut();
    let error = unsafe {
        GetSecurityInfo(
            pipe,
            SE_KERNEL_OBJECT,
            OWNER_SECURITY_INFORMATION,
            &mut owner,
            null_mut(),
            null_mut(),
            null_mut(),
            &mut descriptor.0,
        )
    };
    if error != 0 {
        return Err(io::Error::from_raw_os_error(error as i32));
    }
    if owner.is_null() || unsafe { IsWellKnownSid(owner, WinBuiltinAdministratorsSid) } == 0 {
        return Err(denied());
    }
    Ok(())
}

fn token_value(token: HANDLE, field: TOKEN_INFORMATION_CLASS) -> io::Result<u32> {
    let mut value = 0u32;
    let mut size = 0;
    check(unsafe {
        GetTokenInformation(token, field, (&mut value as *mut u32).cast(), 4, &mut size)
    })?;
    if size != 4 {
        return Err(denied());
    }
    Ok(value)
}

pub fn read_frame(pipe: &mut Pipe, limit: usize) -> io::Result<Vec<u8>> {
    read_frame_until(pipe, limit, Instant::now() + IO_TIMEOUT)
}

fn read_frame_until(pipe: &Pipe, limit: usize, deadline: Instant) -> io::Result<Vec<u8>> {
    let mut header = [0; 4];
    read_wait(pipe, &mut header, deadline)?;
    let size = u32::from_le_bytes(header) as usize;
    if size > limit {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Thông điệp vượt quá kích thước cho phép",
        ));
    }
    let mut payload = vec![0; size];
    read_wait(pipe, &mut payload, deadline)?;
    Ok(payload)
}

fn read_wait(pipe: &Pipe, output: &mut [u8], deadline: Instant) -> io::Result<()> {
    let mut done = 0;
    while done < output.len() {
        if Instant::now() >= deadline {
            return Err(timed_out());
        }
        done += pipe.read(&mut output[done..], deadline)?;
    }
    Ok(())
}

pub fn write_frame(pipe: &mut Pipe, payload: &[u8]) -> io::Result<()> {
    let deadline = Instant::now() + IO_TIMEOUT;
    let mut message = Vec::with_capacity(payload.len() + 4);
    message.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    message.extend_from_slice(payload);
    let mut done = 0;
    while done < message.len() {
        if Instant::now() >= deadline {
            return Err(timed_out());
        }
        done += pipe.write(&message[done..], deadline)?;
    }
    Ok(())
}

fn timed_out() -> io::Error {
    io::Error::new(io::ErrorKind::TimedOut, "Hết thời gian chờ phản hồi")
}

pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

pub(crate) fn open_file(handle: HANDLE) -> io::Result<File> {
    if handle == INVALID_HANDLE_VALUE || handle.is_null() {
        return Err(io::Error::last_os_error());
    }
    Ok(unsafe { File::from_raw_handle(handle) })
}

fn check(result: i32) -> io::Result<()> {
    if result != 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

fn denied() -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        "Không xác minh được quyền truy cập kênh tìm kiếm",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    static NEXT: AtomicU32 = AtomicU32::new(0);

    fn listener() -> (Server, Vec<u16>) {
        let name = wide(&format!(
            r"\\.\pipe\gonavo-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let server = Pipe::new(unsafe {
            CreateNamedPipeW(
                name.as_ptr(),
                PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE | FILE_FLAG_OVERLAPPED,
                PIPE_REJECT_REMOTE_CLIENTS,
                1,
                PIPE_BUFFER,
                REQUEST_LIMIT as u32 + 4,
                0,
                null(),
            )
        })
        .map(Server)
        .unwrap();
        (server, name)
    }

    fn dial(name: &[u16]) -> Pipe {
        Pipe::new(unsafe {
            CreateFileW(
                name.as_ptr(),
                CLIENT_ACCESS,
                0,
                null(),
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED,
                null_mut(),
            )
        })
        .unwrap()
    }

    #[test]
    fn accept_waits_for_a_client_and_frames_cross_both_ways() {
        let (mut server, name) = listener();
        let peer = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(20));
            let mut client = dial(&name);
            write_frame(&mut client, b"query").unwrap();
            let answer = read_frame(&mut client, RESPONSE_LIMIT).unwrap();
            write_frame(&mut client, &[]).unwrap();
            answer
        });
        let mut seen = Vec::new();
        server
            .accept(|pipe| {
                seen = read_frame(pipe, REQUEST_LIMIT)?;
                write_frame(pipe, b"answer")?;
                read_frame(pipe, 0).map(drop)
            })
            .unwrap();
        assert_eq!(seen, b"query");
        assert_eq!(peer.join().unwrap(), b"answer");
    }

    #[test]
    fn two_threads_impersonate_one_client_at_the_same_time() {
        let (mut server, name) = listener();
        let peer = std::thread::spawn(move || {
            let mut client = dial(&name);
            write_frame(&mut client, b"query").unwrap();
            let answer = read_frame(&mut client, RESPONSE_LIMIT).unwrap();
            write_frame(&mut client, &[]).unwrap();
            answer
        });
        server
            .accept(|pipe| {
                read_frame(pipe, REQUEST_LIMIT)?;
                let endpoint = Endpoint::new();
                let shared = &*pipe;
                let start = std::sync::Barrier::new(2);
                let outcomes: Vec<io::Result<()>> = std::thread::scope(|scope| {
                    let workers: Vec<_> = (0..2)
                        .map(|_| {
                            scope.spawn(|| {
                                start.wait();
                                for _ in 0..200 {
                                    let identity = endpoint.impersonate(shared)?;
                                    let mut token = null_mut();
                                    check(unsafe {
                                        OpenThreadToken(
                                            GetCurrentThread(),
                                            TOKEN_QUERY,
                                            1,
                                            &mut token,
                                        )
                                    })?;
                                    drop(unsafe { OwnedHandle::from_raw_handle(token) });
                                    drop(identity);
                                    let mut after = null_mut();
                                    let reverted = unsafe {
                                        OpenThreadToken(
                                            GetCurrentThread(),
                                            TOKEN_QUERY,
                                            1,
                                            &mut after,
                                        )
                                    };
                                    assert_eq!(reverted, 0);
                                }
                                Ok(())
                            })
                        })
                        .collect();
                    workers
                        .into_iter()
                        .map(|worker| worker.join().unwrap())
                        .collect()
                });
                for outcome in outcomes {
                    outcome?;
                }
                write_frame(pipe, b"answer")?;
                read_frame(pipe, 0).map(drop)
            })
            .unwrap();
        assert_eq!(peer.join().unwrap(), b"answer");
    }

    #[test]
    fn accept_skips_a_client_that_left_before_sending() {
        let (mut server, name) = listener();
        drop(dial(&name));
        let mut called = false;
        server
            .accept(|_| {
                called = true;
                Ok(())
            })
            .unwrap();
        assert!(!called);
    }

    #[test]
    fn frame_over_the_limit_is_rejected() {
        let (server, name) = listener();
        let mut client = dial(&name);
        write_frame(&mut client, b"hello").unwrap();
        let error = read_frame_until(&server.0, 4, Instant::now() + IO_TIMEOUT).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    }

    #[test]
    fn silent_peer_times_out_and_the_pipe_stays_usable() {
        let (server, name) = listener();
        let mut client = dial(&name);
        let started = Instant::now();
        let error =
            read_frame_until(&server.0, 16, started + Duration::from_millis(60)).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::TimedOut);
        assert!(started.elapsed() < Duration::from_secs(2));
        write_frame(&mut client, b"late").unwrap();
        let frame = read_frame_until(&server.0, 16, Instant::now() + IO_TIMEOUT).unwrap();
        assert_eq!(frame, b"late");
    }

    #[test]
    fn closed_peer_fails_without_waiting_for_the_deadline() {
        let (server, name) = listener();
        drop(dial(&name));
        let started = Instant::now();
        let error = read_frame_until(&server.0, 16, started + IO_TIMEOUT).unwrap_err();
        assert_ne!(error.kind(), io::ErrorKind::TimedOut);
        assert!(started.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn large_frame_above_pipe_buffer_transfers_without_deadlock() {
        let (mut server, name) = listener();
        let payload = vec![0x5Au8; 512 * 1024];
        let expected = payload.clone();
        let peer = std::thread::spawn(move || {
            let mut client = dial(&name);
            write_frame(&mut client, b"big").unwrap();
            let answer = read_frame(&mut client, RESPONSE_LIMIT).unwrap();
            write_frame(&mut client, &[]).unwrap();
            answer
        });
        server
            .accept(|pipe| {
                let request = read_frame(pipe, REQUEST_LIMIT)?;
                assert_eq!(request, b"big");
                write_frame(pipe, &payload)?;
                read_frame(pipe, 0).map(drop)
            })
            .unwrap();
        assert_eq!(peer.join().unwrap(), expected);
    }
}
