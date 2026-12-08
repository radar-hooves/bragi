use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::ptr::null;
use std::sync::Arc;
use std::time::Duration;

use windows_sys::Win32::Foundation::{
    ERROR_BROKEN_PIPE, ERROR_IO_PENDING, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows_sys::Win32::Storage::FileSystem::{FILE_FLAG_OVERLAPPED, ReadFile, WriteFile};
use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows_sys::Win32::System::Threading::{CreateEventW, WaitForSingleObject};

pub(super) struct Stream {
    pipe: Arc<File>,
    event: OwnedHandle,
    timeout_ms: u32,
}

pub(super) fn connect(
    path: &Path,
    read_timeout: Duration,
    write_timeout: Duration,
) -> io::Result<(Stream, Stream)> {
    let pipe = Arc::new(
        OpenOptions::new()
            .read(true)
            .write(true)
            .share_mode(0)
            .custom_flags(FILE_FLAG_OVERLAPPED)
            .open(path)?,
    );
    Ok((
        Stream::new(pipe.clone(), read_timeout)?,
        Stream::new(pipe, write_timeout)?,
    ))
}

impl Stream {
    fn new(pipe: Arc<File>, timeout: Duration) -> io::Result<Self> {
        // Null parameters request an unnamed, non-inheritable event.
        let event = unsafe { CreateEventW(null(), 1, 0, null()) };
        if event.is_null() {
            return Err(io::Error::last_os_error());
        }
        Ok(Self {
            pipe,
            event: unsafe { OwnedHandle::from_raw_handle(event) },
            timeout_ms: timeout.as_millis().min(u128::from(u32::MAX - 1)) as u32,
        })
    }

    fn transfer(
        &mut self,
        start: impl FnOnce(&mut OVERLAPPED, &mut u32) -> i32,
    ) -> io::Result<usize> {
        let pipe = self.pipe.as_raw_handle();
        let mut operation = OVERLAPPED {
            hEvent: self.event.as_raw_handle(),
            ..Default::default()
        };
        let mut bytes = 0;
        if start(&mut operation, &mut bytes) != 0 {
            return Ok(bytes as usize);
        }
        let error = io::Error::last_os_error();
        if error.raw_os_error() != Some(ERROR_IO_PENDING as i32) {
            return Err(error);
        }

        // Keep both the operation and caller's buffer alive until Windows
        // completes the request, including after cancellation.
        unsafe {
            match WaitForSingleObject(operation.hEvent, self.timeout_ms) {
                WAIT_OBJECT_0 => {
                    if GetOverlappedResult(pipe, &operation, &mut bytes, 0) != 0 {
                        return Ok(bytes as usize);
                    }
                    Err(io::Error::last_os_error())
                }
                status => {
                    let error = if status == WAIT_TIMEOUT {
                        io::ErrorKind::TimedOut.into()
                    } else {
                        io::Error::last_os_error()
                    };
                    CancelIoEx(pipe, &operation);
                    if GetOverlappedResult(pipe, &operation, &mut bytes, 1) != 0 {
                        return Ok(bytes as usize);
                    }
                    Err(error)
                }
            }
        }
    }
}

impl Read for Stream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let pipe = self.pipe.as_raw_handle();
        let len = buf.len().min(u32::MAX as usize) as u32;
        let result = self.transfer(|operation, bytes| unsafe {
            ReadFile(pipe, buf.as_mut_ptr(), len, bytes, operation)
        });
        match result {
            Err(e) if e.raw_os_error() == Some(ERROR_BROKEN_PIPE as i32) => Ok(0),
            result => result,
        }
    }
}

impl Write for Stream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let pipe = self.pipe.as_raw_handle();
        let len = buf.len().min(u32::MAX as usize) as u32;
        self.transfer(|operation, bytes| unsafe {
            WriteFile(pipe, buf.as_ptr(), len, bytes, operation)
        })
    }

    fn flush(&mut self) -> io::Result<()> {
        // Writes are already unbuffered. FlushFileBuffers would wait for mpv.
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::windows::named_pipe::ServerOptions;

    #[tokio::test]
    async fn read_timeout_leaves_pipe_usable_and_blocked_writes_time_out() {
        let path = Path::new(r"\\.\pipe\bragi-mpv-timeout-test");
        let mut server = ServerOptions::new()
            .first_pipe_instance(true)
            .create(path)
            .unwrap();
        let timeout = Duration::from_millis(100);
        let (mut reader, mut writer) = connect(path, timeout, timeout).unwrap();
        server.connect().await.unwrap();

        let mut byte = [0];
        assert_eq!(
            reader.read(&mut byte).unwrap_err().kind(),
            io::ErrorKind::TimedOut
        );
        server.write_all(b"r").await.unwrap();
        reader.read_exact(&mut byte).unwrap();
        assert_eq!(&byte, b"r");

        writer.write_all(b"w").unwrap();
        server.read_exact(&mut byte).await.unwrap();
        assert_eq!(&byte, b"w");

        let error = writer.write_all(&vec![0; 1024 * 1024]).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::TimedOut);
    }
}
