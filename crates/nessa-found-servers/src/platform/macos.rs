#![allow(clippy::disallowed_types)]

use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::Duration;

use nix::sys::signal::{kill, Signal};
use nix::unistd::{getsid, Pid};

use super::by_lsof::{seen_by, System};
use crate::mine::Seen;

const LSOF: &str = "/usr/sbin/lsof";

const MOST_FOR_LSOF: Duration = Duration::from_secs(2);

struct ThisMac;

impl System for ThisMac {
    fn lsof(&self, arguments: &[&str]) -> Option<Vec<u8>> {
        let mut lsof = Command::new(LSOF);
        lsof.args(arguments).env("LC_ALL", "C");
        lsof.stdin(Stdio::null()).stdout(Stdio::piped());
        let lsof = lsof.stderr(Stdio::piped()).spawn().ok()?;
        let process = Pid::from_raw(lsof.id().try_into().ok()?);
        let (ends, ended) = mpsc::channel::<()>();
        let late = thread::spawn(move || {
            if ended.recv_timeout(MOST_FOR_LSOF) == Err(RecvTimeoutError::Timeout) {
                let _ = kill(process, Signal::SIGKILL);
            }
        });
        let said = lsof.wait_with_output();
        drop(ends);
        late.join().ok()?;
        what_it_said(said.ok()?)
    }

    fn session(&self, process: u32) -> Option<u32> {
        let process = Pid::from_raw(process.try_into().ok()?);
        getsid(Some(process)).ok()?.as_raw().try_into().ok()
    }
}

fn what_it_said(said: Output) -> Option<Vec<u8>> {
    let code = said.status.code()?;
    let found_nothing = code == 1 && said.stderr.is_empty();
    (code == 0 || found_nothing || !said.stdout.is_empty()).then_some(said.stdout)
}

pub(crate) fn seen(folder: &Path) -> Option<Seen> {
    seen_by(&ThisMac, folder)
}
