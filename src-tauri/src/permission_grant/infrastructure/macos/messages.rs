#![allow(clippy::disallowed_types)]

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use super::records::finish;

const MAY_READ: &str = "--may-read";
const ASK_AGAIN_AFTER: Duration = Duration::from_secs(1);

#[derive(Default)]
struct Seen {
    may_read: AtomicBool,
    asking: AtomicBool,
}

pub(crate) struct MessagesHelper {
    program: PathBuf,
    seen: Arc<Seen>,
}

impl MessagesHelper {
    pub(crate) fn new(bundle: PathBuf) -> Self {
        Self {
            program: bundle.join("Contents/MacOS/Nessa Messages"),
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

fn ask(program: &PathBuf) -> bool {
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
