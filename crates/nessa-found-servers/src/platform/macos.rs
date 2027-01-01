#![allow(clippy::disallowed_types)]

use std::path::Path;
use std::process::{Command, Stdio};

use nix::unistd::{getsid, Pid};

use super::by_lsof::{seen_by, System};
use crate::mine::Seen;

const LSOF: &str = "/usr/sbin/lsof";

struct ThisMac;

impl System for ThisMac {
    fn lsof(&self, arguments: &[&str]) -> Option<Vec<u8>> {
        let mut lsof = Command::new(LSOF);
        lsof.args(arguments).env("LC_ALL", "C");
        let said = lsof.stdin(Stdio::null()).output().ok()?;
        let found_nothing = said.status.code() == Some(1) && said.stderr.is_empty();
        (said.status.success() || found_nothing || !said.stdout.is_empty()).then_some(said.stdout)
    }

    fn session(&self, process: u32) -> Option<u32> {
        let process = Pid::from_raw(process.try_into().ok()?);
        getsid(Some(process)).ok()?.as_raw().try_into().ok()
    }
}

pub(crate) fn seen(folder: &Path) -> Option<Seen> {
    seen_by(&ThisMac, folder)
}
