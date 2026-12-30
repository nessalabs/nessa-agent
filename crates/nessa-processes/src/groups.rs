#[cfg(windows)]
pub use crate::jobs::{end, started, still_runs};
#[cfg(unix)]
use crate::{Processes, SystemProcesses};

#[cfg(unix)]
pub fn started(group: u32) -> Option<u64> {
    SystemProcesses.facts(group).map(|facts| facts.started)
}

#[cfg(unix)]
pub fn still_runs(group: u32, started: u64) -> bool {
    if started == 0 {
        return false;
    }
    match SystemProcesses.facts(group) {
        Some(facts) => facts.started == started,
        None => group_members(group).into_iter().any(|member| {
            SystemProcesses
                .facts(member)
                .is_some_and(|facts| facts.started >= started)
        }),
    }
}

#[cfg(unix)]
pub fn end(group: u32, started: u64) -> bool {
    if group <= 1 || group > i32::MAX as u32 || started == 0 {
        return false;
    }
    if !still_runs(group, started) {
        return true;
    }
    let Ok(target) = libc::pid_t::try_from(group) else {
        return false;
    };
    // SAFETY: killpg only sends a signal to the verified process group.
    let sent = unsafe { libc::killpg(target, libc::SIGKILL) } == 0;
    sent || std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH)
}

#[cfg(target_os = "linux")]
fn group_members(group: u32) -> Vec<u32> {
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return Vec::new();
    };
    entries
        .filter_map(|entry| entry.ok()?.file_name().to_str()?.parse::<u32>().ok())
        .filter(|pid| {
            std::fs::read_to_string(format!("/proc/{pid}/stat"))
                .ok()
                .and_then(|stat| {
                    let rest = &stat[stat.rfind(')')? + 1..];
                    rest.split_whitespace().nth(2)?.parse::<u32>().ok()
                })
                == Some(group)
        })
        .collect()
}

#[cfg(target_os = "macos")]
fn group_members(group: u32) -> Vec<u32> {
    const PROC_PGRP_ONLY: u32 = 2;
    let mut pids = vec![0 as libc::pid_t; 4096];
    let bytes = libc::c_int::try_from(pids.len() * std::mem::size_of::<libc::pid_t>())
        .unwrap_or(libc::c_int::MAX);
    // SAFETY: proc_listpids writes at most `bytes` into the buffer it is given.
    let wrote =
        unsafe { libc::proc_listpids(PROC_PGRP_ONLY, group, pids.as_mut_ptr().cast(), bytes) };
    let count = usize::try_from(wrote).unwrap_or(0) / std::mem::size_of::<libc::pid_t>();
    pids.into_iter()
        .take(count)
        .filter_map(|pid| u32::try_from(pid).ok())
        .filter(|pid| *pid > 0)
        .collect()
}

#[cfg(all(unix, not(any(target_os = "linux", target_os = "macos"))))]
fn group_members(_: u32) -> Vec<u32> {
    Vec::new()
}

#[cfg(target_os = "linux")]
pub fn boot() -> Option<u64> {
    std::fs::read_to_string("/proc/stat")
        .ok()?
        .lines()
        .find_map(|line| line.strip_prefix("btime ")?.trim().parse().ok())
}

#[cfg(target_os = "macos")]
pub fn boot() -> Option<u64> {
    let mut booted: libc::timeval = libc::timeval {
        tv_sec: 0,
        tv_usec: 0,
    };
    let mut size = std::mem::size_of::<libc::timeval>();
    // SAFETY: sysctlbyname writes at most `size` bytes into the timeval it is given.
    let read = unsafe {
        libc::sysctlbyname(
            c"kern.boottime".as_ptr(),
            (&mut booted as *mut libc::timeval).cast(),
            &mut size,
            std::ptr::null_mut(),
            0,
        )
    };
    (read == 0)
        .then(|| u64::try_from(booted.tv_sec).ok())
        .flatten()
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub fn boot() -> Option<u64> {
    None
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::process::CommandExt;
    use std::process::Command;

    #[test]
    fn rejects_invalid_group_ids_and_zero_start_time() {
        assert!(!end(0, 1));
        assert!(!end(1, 1));
        assert!(!end((i32::MAX as u32) + 1, 1));
        assert!(!end(u32::MAX, 1));
        assert!(!end(std::process::id(), 0));
    }

    #[test]
    fn mismatched_start_time_does_not_kill_process_group() {
        let mut command = Command::new("sleep");
        command.arg("30");
        // SAFETY: setpgid(0, 0) is async-signal-safe.
        unsafe {
            command.pre_exec(|| {
                if libc::setpgid(0, 0) != 0 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let mut child = command.spawn().expect("sleep starts");
        let group = child.id();
        let begun = started(group).expect("child start time");
        assert!(still_runs(group, begun));

        assert!(end(group, begun.wrapping_add(1)));
        assert!(still_runs(group, begun));
        assert!(child.try_wait().expect("try_wait").is_none());

        assert!(end(group, begun));
        let _ = child.wait();
        assert!(!still_runs(group, begun));
    }
}
