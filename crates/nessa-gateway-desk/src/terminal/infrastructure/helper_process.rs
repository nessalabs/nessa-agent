#![allow(clippy::disallowed_types)]

use std::io;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

pub struct HelperSpawn {
    pub program: PathBuf,
    pub socket: PathBuf,
}

pub trait HelperChild: Send {
    fn id(&self) -> u32;
    fn try_wait(&mut self) -> bool;
    fn kill(&mut self);
    fn wait(&mut self);
    fn attached(&mut self, _pid: u32) {}
    fn is_awaited(&self, _peer: u32) -> bool {
        true
    }
    fn release(&mut self) {}
}

pub trait HelperSpawner: Send + Sync {
    fn spawn(&self, spec: &HelperSpawn) -> io::Result<Box<dyn HelperChild>>;
}

pub struct SystemHelper;

impl HelperSpawner for SystemHelper {
    fn spawn(&self, spec: &HelperSpawn) -> io::Result<Box<dyn HelperChild>> {
        let child = Command::new(&spec.program)
            .arg("--socket")
            .arg(&spec.socket)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        Ok(Box::new(SystemChild {
            child,
            exited: false,
        }))
    }
}

struct SystemChild {
    child: Child,
    exited: bool,
}

impl HelperChild for SystemChild {
    fn id(&self) -> u32 {
        self.child.id()
    }

    fn try_wait(&mut self) -> bool {
        if self.exited {
            return true;
        }
        if matches!(self.child.try_wait(), Ok(Some(_))) {
            self.exited = true;
        }
        self.exited
    }

    fn kill(&mut self) {
        if !self.exited {
            let _ = self.child.kill();
        }
    }

    fn wait(&mut self) {
        if !self.exited {
            self.exited = true;
            let _ = self.child.wait();
        }
    }
}
