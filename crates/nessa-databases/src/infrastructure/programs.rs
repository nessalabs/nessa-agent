#![allow(clippy::disallowed_types)]

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{ExitStatus, Stdio};
use tokio::process::Command;

pub(crate) struct Run {
    pub(crate) program: PathBuf,
    pub(crate) args: Vec<OsString>,
    pub(crate) envs: Vec<(&'static str, OsString)>,
    pub(crate) is_at_home: bool,
}

impl Run {
    pub(crate) fn new(program: impl Into<PathBuf>) -> Self {
        Self {
            program: program.into(),
            args: Vec::new(),
            envs: Vec::new(),
            is_at_home: false,
        }
    }

    pub(crate) fn arg(self, arg: impl Into<OsString>) -> Self {
        self.args([arg])
    }

    pub(crate) fn args(mut self, args: impl IntoIterator<Item = impl Into<OsString>>) -> Self {
        self.args.extend(args.into_iter().map(Into::into));
        self
    }

    pub(crate) fn env(mut self, name: &'static str, value: impl Into<OsString>) -> Self {
        self.envs.push((name, value.into()));
        self
    }

    pub(crate) fn at_home(mut self) -> Self {
        self.is_at_home = true;
        self
    }
}

pub(crate) trait Programs {
    fn is_there(&self, program: &Path) -> bool;
    fn names_in(&self, folder: &Path) -> Vec<String>;
    async fn said(&self, run: Run) -> Option<String>;
    async fn pipes(&self, reads: Run, writes: Run) -> bool;
}

pub(crate) struct ProgramsHere;

fn command(run: Run) -> Command {
    let mut command = Command::new(run.program);
    command.args(run.args).envs(run.envs).kill_on_drop(true);
    if run.is_at_home {
        command.envs(std::env::home_dir().map(|home| ("HOME", home)));
    }
    command
}

fn went_well(ended: std::io::Result<ExitStatus>) -> bool {
    ended.is_ok_and(|status| status.success())
}

impl Programs for ProgramsHere {
    fn is_there(&self, program: &Path) -> bool {
        program.is_file()
    }

    fn names_in(&self, folder: &Path) -> Vec<String> {
        let all = std::fs::read_dir(folder).into_iter().flatten().flatten();
        all.filter_map(|one| one.file_name().into_string().ok())
            .collect()
    }

    async fn said(&self, run: Run) -> Option<String> {
        let said = command(run).stdin(Stdio::null()).output().await.ok()?;
        let is_good = said.status.success();
        is_good.then(|| String::from_utf8_lossy(&said.stdout).into_owned())
    }

    async fn pipes(&self, reads: Run, writes: Run) -> bool {
        let mut reads = command(reads);
        reads
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let Ok(mut reads) = reads.spawn() else {
            return false;
        };
        let text = reads.stdout.take().map(TryInto::<Stdio>::try_into);
        let Some(Ok(text)) = text else {
            return false;
        };
        let mut writes = command(writes);
        writes
            .stdin(text)
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let writing = writes.spawn();
        drop(writes);
        let Ok(mut writes) = writing else {
            return false;
        };
        let (read, written) = tokio::join!(reads.wait(), writes.wait());
        went_well(read) && went_well(written)
    }
}
