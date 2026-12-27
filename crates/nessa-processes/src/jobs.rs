use super::NotStarted;
use std::collections::BTreeMap;
use std::io;
use std::mem::size_of;
use std::os::windows::io::{AsRawHandle, BorrowedHandle, FromRawHandle, OwnedHandle};
use std::sync::{Mutex, MutexGuard, PoisonError};
use windows_sys::Win32::Foundation::{ERROR_NOT_FOUND, FILETIME, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Thread32First, Thread32Next, TH32CS_SNAPTHREAD, THREADENTRY32,
};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectBasicAccountingInformation,
    JobObjectExtendedLimitInformation, QueryInformationJobObject, SetInformationJobObject,
    TerminateJobObject, JOBOBJECT_BASIC_ACCOUNTING_INFORMATION,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};
use windows_sys::Win32::System::Threading::{
    GetProcessId, GetProcessTimes, OpenThread, ResumeThread, CREATE_SUSPENDED,
    THREAD_SUSPEND_RESUME,
};

pub const HELD: u32 = CREATE_SUSPENDED;

const ENDED: u32 = 1;

static JOBS: Mutex<BTreeMap<(u32, u64), OwnedHandle>> = Mutex::new(BTreeMap::new());

fn jobs() -> MutexGuard<'static, BTreeMap<(u32, u64), OwnedHandle>> {
    JOBS.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn let_run_recorded<R>(
    process: BorrowedHandle<'_>,
    record: impl FnOnce(u32) -> Result<(), R>,
) -> Result<u64, NotStarted<R>> {
    // SAFETY: a process handle the caller holds.
    let pid = unsafe { GetProcessId(process.as_raw_handle()) };
    let started = contain(pid, process).map_err(NotStarted::Failed)?;
    record(pid).map_err(NotStarted::Refused)?;
    let_run(pid).map_err(NotStarted::Failed)?;
    Ok(started)
}

fn contain(pid: u32, process: BorrowedHandle<'_>) -> io::Result<u64> {
    let started = creation(process)?;
    // SAFETY: a job of its own, with no name and no inheritable handle.
    let made = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
    if made.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the handle was just made and nothing else owns it.
    let job = unsafe { OwnedHandle::from_raw_handle(made) };
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    // SAFETY: a live job handle and a buffer of the size the class asks for.
    let limited = unsafe {
        SetInformationJobObject(
            job.as_raw_handle(),
            JobObjectExtendedLimitInformation,
            (&raw const limits).cast(),
            size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        )
    };
    if limited == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: both handles are live, and the caller holds the process.
    if unsafe { AssignProcessToJobObject(job.as_raw_handle(), process.as_raw_handle()) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let mut jobs = jobs();
    jobs.retain(|_, job| running(job));
    jobs.insert((pid, started), job);
    Ok(started)
}

fn let_run(pid: u32) -> io::Result<()> {
    // SAFETY: asks for a snapshot of every thread; the handle is checked below.
    let taken = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) };
    if taken == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the handle was just made and nothing else owns it.
    let snapshot = unsafe { OwnedHandle::from_raw_handle(taken) };
    let mut entry = THREADENTRY32 {
        dwSize: size_of::<THREADENTRY32>() as u32,
        ..Default::default()
    };
    let mut resumed = false;
    // SAFETY: a live snapshot and an entry that names its own size.
    let mut more = unsafe { Thread32First(snapshot.as_raw_handle(), &mut entry) } != 0;
    while more {
        if entry.th32OwnerProcessID == pid {
            resume(entry.th32ThreadID)?;
            resumed = true;
        }
        // SAFETY: as above.
        more = unsafe { Thread32Next(snapshot.as_raw_handle(), &mut entry) } != 0;
    }
    if resumed {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(ERROR_NOT_FOUND as i32))
    }
}

fn resume(thread: u32) -> io::Result<()> {
    // SAFETY: opens a thread by id; the handle is checked below.
    let opened = unsafe { OpenThread(THREAD_SUSPEND_RESUME, 0, thread) };
    if opened.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the handle was just made and nothing else owns it.
    let thread = unsafe { OwnedHandle::from_raw_handle(opened) };
    // SAFETY: a live thread handle with the right to resume it.
    if unsafe { ResumeThread(thread.as_raw_handle()) } == u32::MAX {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

pub fn started(pid: u32) -> Option<u64> {
    jobs()
        .range((pid, 0)..=(pid, u64::MAX))
        .next_back()
        .map(|((_, started), _)| *started)
}

pub fn still_runs(pid: u32, started: u64) -> bool {
    let mut jobs = jobs();
    let runs = jobs.get(&(pid, started)).is_some_and(running);
    if !runs {
        jobs.remove(&(pid, started));
    }
    runs
}

pub fn end(pid: u32, started: u64) -> bool {
    let jobs = jobs();
    let Some(job) = jobs.get(&(pid, started)) else {
        return true;
    };
    // SAFETY: a live job handle this table owns.
    unsafe { TerminateJobObject(job.as_raw_handle(), ENDED) != 0 }
}

fn running(job: &OwnedHandle) -> bool {
    let mut counts = JOBOBJECT_BASIC_ACCOUNTING_INFORMATION::default();
    // SAFETY: a live job handle and a buffer of the size the class asks for.
    let read = unsafe {
        QueryInformationJobObject(
            job.as_raw_handle(),
            JobObjectBasicAccountingInformation,
            (&raw mut counts).cast(),
            size_of::<JOBOBJECT_BASIC_ACCOUNTING_INFORMATION>() as u32,
            std::ptr::null_mut(),
        )
    };
    read == 0 || counts.ActiveProcesses > 0
}

fn creation(process: BorrowedHandle<'_>) -> io::Result<u64> {
    let mut times = [FILETIME::default(); 4];
    let [created, exited, kernel, user] = &mut times;
    // SAFETY: a process handle the caller holds and four live out-parameters.
    if unsafe { GetProcessTimes(process.as_raw_handle(), created, exited, kernel, user) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok((u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::windows::{io::AsHandle, process::CommandExt};
    use std::process::{Child, Command, Stdio};
    use std::time::Duration;

    fn held(script: &str) -> Child {
        let child = Command::new("cmd")
            .args(["/C", script])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .creation_flags(HELD)
            .spawn()
            .unwrap();
        contain(child.id(), child.as_handle()).unwrap();
        child
    }

    fn soon(mut holds: impl FnMut() -> bool) -> bool {
        (0..500).any(|_| {
            holds() || {
                std::thread::sleep(Duration::from_millis(20));
                false
            }
        })
    }

    #[test]
    fn a_held_process_runs_nothing_until_it_is_let_run() {
        let folder = std::env::temp_dir().join(format!("nessa-held-{}", std::process::id()));
        let mut child = held(&format!("mkdir {}", folder.display()));
        std::thread::sleep(Duration::from_millis(300));
        assert!(!folder.exists());
        let_run(child.id()).unwrap();
        assert!(child.wait().unwrap().success());
        assert!(folder.exists());
        std::fs::remove_dir(folder).unwrap();
    }

    #[test]
    fn a_job_runs_until_what_its_process_left_behind_is_ended() {
        let mut child = held("start /b ping -n 60 127.0.0.1");
        let pid = child.id();
        let begun = started(pid).unwrap();
        let_run(pid).unwrap();
        child.wait().unwrap();
        assert!(still_runs(pid, begun), "what it started outlives it");
        assert!(end(pid, begun + 1));
        assert!(!still_runs(pid, begun + 1));
        assert!(still_runs(pid, begun), "another start is another process");
        assert!(end(pid, begun));
        assert!(soon(|| !still_runs(pid, begun)));
        assert_eq!(started(pid), None);
    }

    #[test]
    fn a_process_this_run_did_not_start_is_not_running() {
        assert!(!still_runs(std::process::id(), 1));
        assert!(end(std::process::id(), 1));
        assert_eq!(started(std::process::id()), None);
    }
}
