#![allow(clippy::disallowed_types)]

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use nessa_messages_helper::{executable_of, is_nessas_server, run_if_asked, MAY_READ};

use super::records::finish;

pub(crate) fn run_if_asked_for_messages() -> Option<ExitCode> {
    run_if_asked(is_nessas_server)
}

const ASK_AGAIN_AFTER: Duration = Duration::from_secs(1);

#[derive(Default)]
struct Seen {
    may_read: AtomicBool,
    asking: AtomicBool,
}

pub(crate) struct FullDisk {
    program: PathBuf,
    seen: Arc<Seen>,
}

impl FullDisk {
    pub(crate) fn new(nessa: &Path) -> Self {
        Self {
            program: executable_of(nessa),
            seen: Arc::default(),
        }
    }

    pub(super) fn may_read(&self) -> bool {
        let may_read = ask(&self.program);
        self.seen.may_read.store(may_read, Ordering::Release);
        may_read
    }

    pub(super) fn may_read_lately(&self) -> bool {
        if !self.seen.asking.swap(true, Ordering::AcqRel) {
            let (program, seen) = (self.program.clone(), Arc::clone(&self.seen));
            std::thread::spawn(move || {
                seen.may_read.store(ask(&program), Ordering::Release);
                nessa_timer::clock::os::sleep(ASK_AGAIN_AFTER);
                seen.asking.store(false, Ordering::Release);
            });
        }
        self.seen.may_read.load(Ordering::Acquire)
    }
}

fn ask(program: &Path) -> bool {
    let home = std::env::var_os("HOME").unwrap_or_default();
    Command::new(program)
        .arg(MAY_READ)
        .env_clear()
        .env("HOME", home)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| error.to_string())
        .and_then(finish)
        .is_ok()
}
