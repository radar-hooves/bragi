//! Assign mpv to a kill-on-close job atomically during process creation.

use std::ffi::OsStr;
use std::io;
use std::mem::{size_of, zeroed};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::os::windows::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};
use std::ptr::{null, null_mut};
use std::sync::OnceLock;

use windows_sys::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
use windows_sys::Win32::System::JobObjects::{
    CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JobObjectExtendedLimitInformation, SetInformationJobObject,
};
use windows_sys::Win32::System::Threading::{
    CREATE_NO_WINDOW, CreateProcessW, DeleteProcThreadAttributeList, EXTENDED_STARTUPINFO_PRESENT,
    GetExitCodeProcess, INFINITE, InitializeProcThreadAttributeList, LPPROC_THREAD_ATTRIBUTE_LIST,
    PROC_THREAD_ATTRIBUTE_JOB_LIST, PROCESS_INFORMATION, STARTUPINFOEXW, TerminateProcess,
    UpdateProcThreadAttribute, WaitForSingleObject,
};

static RESOURCE_DIR: OnceLock<PathBuf> = OnceLock::new();

pub(crate) fn set_resource_dir(path: PathBuf) {
    let _ = RESOURCE_DIR.set(path);
}

pub(super) fn find_mpv() -> Option<PathBuf> {
    RESOURCE_DIR
        .get()
        .map(|dir| dir.join("mpv/mpv.exe"))
        .filter(|path| path.is_file())
        .or_else(|| super::find_on_path("mpv.exe"))
}

pub(crate) fn get_socket_path() -> PathBuf {
    let pid = std::process::id();
    PathBuf::from(format!(r"\\.\pipe\bragi-mpv-{pid}"))
}

// Windows owns the pipe lifetime. The job prevents orphans after a crash.
pub(crate) fn cleanup_endpoint(_: &Path) {}
pub(crate) fn reap_orphaned_mpv() {}

pub(super) fn spawn(command: &mut Command) -> io::Result<MpvChild> {
    // Bragi owns the SMTC session and hardware media commands.
    command.arg("--media-controls=no");
    spawn_in_job(command)
}

pub(crate) struct MpvChild {
    process: OwnedHandle,
    _job: OwnedHandle,
}

impl MpvChild {
    pub(crate) fn kill(&mut self) -> io::Result<()> {
        // SAFETY: the owned process handle remains valid for this call.
        if unsafe { TerminateProcess(self.process.as_raw_handle(), 1) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    pub(crate) fn wait(&mut self) -> io::Result<ExitStatus> {
        // SAFETY: the handle is an owned process with synchronization rights.
        if unsafe { WaitForSingleObject(self.process.as_raw_handle(), INFINITE) } != WAIT_OBJECT_0 {
            return Err(io::Error::last_os_error());
        }
        let mut code = 0;
        // SAFETY: code points to writable storage; the process handle is valid.
        if unsafe { GetExitCodeProcess(self.process.as_raw_handle(), &mut code) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(ExitStatus::from_raw(code))
    }
}

struct Attributes(LPPROC_THREAD_ATTRIBUTE_LIST);

impl Drop for Attributes {
    fn drop(&mut self) {
        // SAFETY: this list was initialized and its backing storage is still alive.
        unsafe { DeleteProcThreadAttributeList(self.0) };
    }
}

/// Quote a single argument using the Windows CRT parsing rules used by mpv.
fn quote_argument(value: &OsStr, output: &mut Vec<u16>) {
    output.push(b'"' as u16);
    let mut slashes = 0;
    for c in value.encode_wide() {
        if c == b'\\' as u16 {
            slashes += 1;
            continue;
        }
        if c == b'"' as u16 {
            output.extend(std::iter::repeat_n(b'\\' as u16, slashes * 2 + 1));
        } else {
            output.extend(std::iter::repeat_n(b'\\' as u16, slashes));
        }
        slashes = 0;
        output.push(c);
    }
    output.extend(std::iter::repeat_n(b'\\' as u16, slashes * 2));
    output.push(b'"' as u16);
}

fn spawn_in_job(command: &Command) -> io::Result<MpvChild> {
    let executable: Vec<u16> = command.get_program().encode_wide().chain([0]).collect();
    let mut arguments = Vec::new();
    quote_argument(command.get_program(), &mut arguments);
    for argument in command.get_args() {
        arguments.push(b' ' as u16);
        quote_argument(argument, &mut arguments);
    }
    if arguments.contains(&0) || executable[..executable.len() - 1].contains(&0) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "mpv argument contains NUL",
        ));
    }
    arguments.push(0);

    // SAFETY: all structures below contain plain Windows ABI values. Handles
    // are adopted immediately, attributes outlive CreateProcessW, and the job
    // handle is non-inheritable. Assignment is part of creation: there is no
    // runnable or suspended unassigned child if Bragi exits during startup.
    unsafe {
        let handle = CreateJobObjectW(null(), null());
        if handle.is_null() {
            return Err(io::Error::last_os_error());
        }
        let job = OwnedHandle::from_raw_handle(handle);
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = zeroed();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if SetInformationJobObject(
            handle,
            JobObjectExtendedLimitInformation,
            (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
            size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        ) == 0
        {
            return Err(io::Error::last_os_error());
        }

        let mut bytes = 0;
        InitializeProcThreadAttributeList(null_mut(), 1, 0, &mut bytes);
        if bytes == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut storage = vec![0usize; bytes.div_ceil(size_of::<usize>())];
        let list = storage.as_mut_ptr().cast();
        if InitializeProcThreadAttributeList(list, 1, 0, &mut bytes) == 0 {
            return Err(io::Error::last_os_error());
        }
        let attributes = Attributes(list);
        let mut job_handle: HANDLE = job.as_raw_handle();
        if UpdateProcThreadAttribute(
            attributes.0,
            0,
            PROC_THREAD_ATTRIBUTE_JOB_LIST as usize,
            (&mut job_handle as *mut HANDLE).cast(),
            size_of::<HANDLE>(),
            null_mut(),
            null(),
        ) == 0
        {
            return Err(io::Error::last_os_error());
        }

        let mut startup: STARTUPINFOEXW = zeroed();
        startup.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
        startup.lpAttributeList = attributes.0;
        let mut process: PROCESS_INFORMATION = zeroed();
        if CreateProcessW(
            executable.as_ptr(),
            arguments.as_mut_ptr(),
            null(),
            null(),
            0,
            EXTENDED_STARTUPINFO_PRESENT | CREATE_NO_WINDOW,
            null(),
            null(),
            &startup.StartupInfo,
            &mut process,
        ) == 0
        {
            return Err(io::Error::last_os_error());
        }
        let process_handle = OwnedHandle::from_raw_handle(process.hProcess);
        let _thread_handle = OwnedHandle::from_raw_handle(process.hThread);
        Ok(MpvChild {
            process: process_handle,
            _job: job,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dropping_owner_job_terminates_its_child() {
        let mut command = Command::new("C:\\Windows\\System32\\cmd.exe");
        command.args(["/C", "ping -n 60 127.0.0.1 >nul"]);
        let child = spawn_in_job(&command).expect("spawn test child in job");
        let handle = child
            .process
            .try_clone()
            .expect("retain observation handle");
        drop(child);
        // SAFETY: the duplicate handle remains valid after the owner is dropped.
        assert_eq!(
            unsafe { WaitForSingleObject(handle.as_raw_handle(), 5000) },
            WAIT_OBJECT_0
        );
    }

    #[test]
    fn failed_creation_returns_no_child() {
        let command = Command::new("C:\\bragi-nonexistent-mpv-test.exe");
        assert!(spawn_in_job(&command).is_err());
    }

    #[test]
    fn quotes_spaces_quotes_and_trailing_slashes() {
        for (input, expected) in [
            ("", "\"\""),
            ("a b", "\"a b\""),
            ("a\"b", "\"a\\\"b\""),
            ("a\\", "\"a\\\\\""),
        ] {
            let mut output = Vec::new();
            quote_argument(OsStr::new(input), &mut output);
            assert_eq!(String::from_utf16_lossy(&output), expected);
        }
    }
}
