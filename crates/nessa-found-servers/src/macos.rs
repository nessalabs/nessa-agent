#![allow(clippy::disallowed_types)]

use crate::lsof::{listeners, places};
use crate::mine::{below, Program, Seen};
use nix::unistd::{getsid, Pid};
use std::collections::BTreeSet;
use std::path::Path;
use std::process::{Command, Stdio};

const LSOF: &str = "/usr/sbin/lsof";

pub(crate) fn seen(folder: &Path) -> Option<Seen> {
    let heard = listeners(&said(&[
        "-w",
        "-nP",
        "+c",
        "0",
        "-iTCP",
        "-sTCP:LISTEN",
        "-FpgRctn",
    ])?);
    if heard.programs.is_empty() {
        return Some(Seen::default());
    }
    let leaders = heard.programs.values().map(|program| program.group);
    let wanted: BTreeSet<_> = heard.programs.keys().copied().chain(leaders).collect();
    let wanted: Vec<_> = wanted.iter().map(u32::to_string).collect();
    let wanted = wanted.join(",");
    let places = places(&said(&[
        "-w", "-nP", "-a", "-d", "cwd", "-p", &wanted, "-FpRn",
    ])?);
    let mut seen = Seen {
        sockets: heard.sockets,
        ..Seen::default()
    };
    for (process, program) in heard.programs {
        let works_in = places.get(&process).and_then(|at| at.works_in.as_deref());
        let Some(below) = works_in.and_then(|works_in| below(folder, works_in)) else {
            continue;
        };
        let Some(session) = session(process) else {
            continue;
        };
        if let Some(leader) = places.get(&program.group) {
            let parent = leader.parent;
            seen.parents_of_leaders.insert(program.group, parent);
        }
        let program = Program {
            parent: program.parent,
            group: program.group,
            session,
            name: program.name,
            below,
        };
        seen.programs.insert(process, program);
    }
    Some(seen)
}

fn said(arguments: &[&str]) -> Option<Vec<u8>> {
    let mut lsof = Command::new(LSOF);
    lsof.args(arguments).env("LC_ALL", "C");
    let said = lsof.stdin(Stdio::null()).output().ok()?;
    let found_nothing = said.status.code() == Some(1) && said.stderr.is_empty();
    (said.status.success() || found_nothing || !said.stdout.is_empty()).then_some(said.stdout)
}

fn session(process: u32) -> Option<u32> {
    let process = Pid::from_raw(process.try_into().ok()?);
    getsid(Some(process)).ok()?.as_raw().try_into().ok()
}
