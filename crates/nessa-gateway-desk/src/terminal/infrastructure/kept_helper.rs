use super::helper_process::{HelperChild, HelperSpawn, HelperSpawner};
use crate::terminal::ipc;
use async_trait::async_trait;
use nessa_processes::{Processes, SystemProcesses};
use shepherd::{
    kept_processes, service_supervisor, EnvPolicy, KeptName, ProcessSpec, Service, ServiceFailure,
    ServiceInstance, ServiceLaunch, ServiceOptions, ServiceStatus, ServiceStop, SupervisorBuilder,
};
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use tokio::sync::watch;

pub struct KeptHelper {
    seen: Arc<AtomicU32>,
    inner: Mutex<Option<Arc<KeptInner>>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Halt {
    Leave,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct AttachedProcess {
    pid: u32,
    started: Option<u64>,
}

struct KeptInner {
    pid: watch::Receiver<u32>,
    connected: Mutex<Option<AttachedProcess>>,
    chosen: Arc<AtomicU32>,
    stop: watch::Sender<Option<Halt>>,
    left: Arc<Left>,
}

struct Left {
    done: Mutex<bool>,
    wake: Condvar,
}

impl Left {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            done: Mutex::new(false),
            wake: Condvar::new(),
        })
    }

    fn signal(&self) {
        let mut done = self
            .done
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *done = true;
        self.wake.notify_all();
    }

    fn is_done(&self) -> bool {
        *self
            .done
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn wait(&self) {
        let mut done = self
            .done
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        while !*done {
            done = self
                .wake
                .wait(done)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
        }
    }
}

struct LeftGuard(Arc<Left>);

impl Drop for LeftGuard {
    fn drop(&mut self) {
        self.0.signal();
    }
}

pub struct KeptHandle {
    inner: Arc<KeptInner>,
}

impl KeptHelper {
    pub fn new(seen: Arc<AtomicU32>) -> Self {
        Self {
            seen,
            inner: Mutex::new(None),
        }
    }
}

impl HelperSpawner for KeptHelper {
    fn spawn(&self, spec: &HelperSpawn) -> io::Result<Box<dyn HelperChild>> {
        let mut slot = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(inner) = slot.as_ref().filter(|inner| !inner.left.is_done()) {
            *inner
                .connected
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = None;
            return Ok(Box::new(KeptHandle {
                inner: Arc::clone(inner),
            }));
        }
        let inner = start(spec, Arc::clone(&self.seen))?;
        *slot = Some(Arc::clone(&inner));
        Ok(Box::new(KeptHandle { inner }))
    }
}

impl HelperChild for KeptHandle {
    fn id(&self) -> u32 {
        *self.inner.pid.borrow()
    }

    fn try_wait(&mut self) -> bool {
        let attached = *self
            .inner
            .connected
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        match attached {
            None => self.inner.left.is_done(),
            Some(proc) => !process_matches(&SystemProcesses, proc),
        }
    }

    fn kill(&mut self) {
        let attached = *self
            .inner
            .connected
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(proc) = attached {
            let _ = kill_verified(&SystemProcesses, proc, |pid| {
                // SAFETY: pid was validated to be in 2..=i32::MAX and matched by start time.
                unsafe { libc::kill(pid, libc::SIGKILL) };
            });
        }
    }

    fn wait(&mut self) {}

    fn attached(&mut self, pid: u32) {
        if valid_signal_pid(pid).is_none() {
            return;
        }
        let started = SystemProcesses.facts(pid).map(|facts| facts.started);
        *self
            .inner
            .connected
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(AttachedProcess { pid, started });
    }

    fn is_awaited(&self, peer: u32) -> bool {
        peer != 0 && peer == self.inner.chosen.load(Ordering::Acquire)
    }

    fn release(&mut self) {
        let _ = self.inner.stop.send(Some(Halt::Leave));
        self.inner.left.wait();
    }
}

struct HelperService {
    program: PathBuf,
    socket: PathBuf,
    directory: PathBuf,
    seen: Arc<AtomicU32>,
    chosen: Arc<AtomicU32>,
}

#[async_trait]
impl Service for HelperService {
    type Ready = ();

    async fn launch(&self) -> Result<ServiceLaunch, ServiceFailure> {
        let spec = ProcessSpec::new(&self.program)
            .arg("--socket")
            .arg(&self.socket)
            .env(EnvPolicy::Clear(Vec::new()))
            .cwd(&self.directory);
        Ok(ServiceLaunch::new(spec)
            .log(self.directory.join("helper.log"))
            .revision(ipc::SPOKEN))
    }

    async fn ready(&self, instance: &ServiceInstance) -> Result<Option<()>, ServiceFailure> {
        self.chosen.store(instance.os_pid, Ordering::Release);
        let seen = self.seen.load(Ordering::Acquire);
        if seen != 0 && seen == instance.os_pid {
            Ok(Some(()))
        } else {
            Ok(None)
        }
    }
}

fn valid_signal_pid(pid: u32) -> Option<libc::pid_t> {
    if pid <= 1 || pid > i32::MAX as u32 {
        return None;
    }
    libc::pid_t::try_from(pid).ok().filter(|&value| value > 1)
}

fn not_started(reason: &dyn std::fmt::Display) {
    tracing::warn!(%reason, "the kept terminal helper could not be supervised");
}

fn process_alive(pid: u32) -> bool {
    let Some(raw_pid) = valid_signal_pid(pid) else {
        return false;
    };
    // SAFETY: raw_pid was validated to be in 2..=i32::MAX; signal 0 only checks liveness.
    let rc = unsafe { libc::kill(raw_pid, 0) };
    rc == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

fn process_matches(processes: &dyn Processes, proc: AttachedProcess) -> bool {
    if valid_signal_pid(proc.pid).is_none() {
        return false;
    }
    match proc.started {
        Some(expected) => processes
            .facts(proc.pid)
            .is_some_and(|facts| facts.started == expected),
        None => process_alive(proc.pid),
    }
}

fn kill_verified(
    processes: &dyn Processes,
    proc: AttachedProcess,
    signal: impl FnOnce(libc::pid_t),
) -> bool {
    let Some(raw_pid) = valid_signal_pid(proc.pid) else {
        return false;
    };
    let Some(expected_started) = proc.started else {
        return false;
    };
    let Some(facts) = processes.facts(proc.pid) else {
        return false;
    };
    if facts.started != expected_started {
        return false;
    }
    signal(raw_pid);
    true
}

fn start(spec: &HelperSpawn, seen: Arc<AtomicU32>) -> io::Result<Arc<KeptInner>> {
    let directory = spec
        .socket
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "socket has no directory"))?
        .to_path_buf();
    std::fs::create_dir_all(&directory)?;
    let (pid_tx, pid_rx) = watch::channel(0u32);
    let (stop_tx, stop_rx) = watch::channel(None);
    let program = spec.program.clone();
    let socket = spec.socket.clone();
    let directory_for_service = directory.clone();
    let left = Left::new();
    let left_for_thread = Arc::clone(&left);
    let chosen = Arc::new(AtomicU32::new(0));
    let chosen_for_service = Arc::clone(&chosen);
    std::thread::Builder::new()
        .name("terminal-helper-kept".into())
        .spawn(move || {
            let _left = LeftGuard(left_for_thread);
            let runtime = match tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                Ok(runtime) => runtime,
                Err(reason) => return not_started(&reason),
            };
            let service = HelperService {
                program,
                socket,
                directory: directory_for_service,
                seen,
                chosen: chosen_for_service,
            };
            runtime.block_on(run_service(service, pid_tx, stop_rx));
        })
        .map_err(io::Error::other)?;
    Ok(Arc::new(KeptInner {
        pid: pid_rx,
        connected: Mutex::new(None),
        chosen,
        stop: stop_tx,
        left,
    }))
}

async fn run_service(
    service: HelperService,
    pid: watch::Sender<u32>,
    mut stop: watch::Receiver<Option<Halt>>,
) {
    let kept = match kept_processes(service.directory.join("kept"), "nessa-gateway") {
        Ok(kept) => kept,
        Err(reason) => return not_started(&reason),
    };
    let name = match KeptName::new("terminal-helper") {
        Ok(name) => name,
        Err(reason) => return not_started(&reason),
    };
    let supervisor = service_supervisor(&SupervisorBuilder::new().build());
    let options = ServiceOptions {
        kept: Some(kept),
        ..ServiceOptions::default()
    };
    let handle = match supervisor.start(name, service, options) {
        Ok(handle) => handle,
        Err(reason) => return not_started(&reason),
    };
    let mut status = handle.status();
    loop {
        let latest = status.borrow_and_update().clone();
        let _ = pid.send(match &latest {
            ServiceStatus::Ready { os_pid, .. } => *os_pid,
            _ => 0,
        });
        if matches!(latest, ServiceStatus::Failed { .. }) {
            break;
        }
        tokio::select! {
            changed = status.changed() => {
                if changed.is_err() {
                    break;
                }
            }
            _ = stop.wait_for(|halt| halt.is_some()) => break,
        }
    }
    handle.stop(ServiceStop::Leave).await;
}

#[cfg(test)]
#[path = "../../../tests/unit/kept_helper.rs"]
mod tests;
