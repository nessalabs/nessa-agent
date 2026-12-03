use super::join::HeldListener;
use super::master::{Master, MasterSlot, SshFailure, SshProgram};
use crate::domain::{Effect, Event, ExitKind, ForwardNames, Owner, OwnerKind, Phase, SshAlias};
use nessa_timer::clock::os as clock;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::SocketAddr;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

const MASTER_START: Duration = Duration::from_secs(45);
const WATCH: Duration = Duration::from_millis(250);
const PROOF_WAIT: Duration = Duration::from_secs(10);
pub const STOP_WITHIN: Duration = Duration::from_secs(10);

static NEXT_FORWARD: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone)]
pub struct ForwardSpec {
    pub program: SshProgram,
    pub alias: SshAlias,
    pub gateway_id: String,
    pub port: Option<u16>,
    pub socket_dir: PathBuf,
    pub stop_within: Duration,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForwardView {
    pub forward: u64,
    pub seq: u64,
    pub gateway_id: String,
    pub alias: String,
    pub address: SocketAddr,
    pub phase: Phase,
    pub generation: u64,
    pub fails: u32,
    pub detail: Option<String>,
}

pub type Watcher = Arc<dyn Fn(&ForwardView) + Send + Sync>;

enum Notice {
    Owner(Event),
    Kill {
        generation: Option<u64>,
    },
    Ready {
        generation: u64,
        local: PathBuf,
    },
    Failed {
        generation: u64,
        kind: ExitKind,
        detail: String,
    },
}

struct State {
    owner: Owner,
    detail: Option<String>,
    seq: u64,
    slots: HashMap<u64, Arc<MasterSlot>>,
    listener: Option<HeldListener>,
}

pub struct HeldForward {
    spec: ForwardSpec,
    forward: u64,
    address: SocketAddr,
    notices: Sender<Notice>,
    state: Arc<Mutex<State>>,
    removed: Arc<(Mutex<bool>, Condvar)>,
}

fn view(spec: &ForwardSpec, forward: u64, address: SocketAddr, state: &State) -> ForwardView {
    ForwardView {
        forward,
        seq: state.seq,
        gateway_id: spec.gateway_id.clone(),
        alias: spec.alias.as_str().to_owned(),
        address,
        phase: state.owner.phase(),
        generation: state.owner.generation(),
        fails: state.owner.fails(),
        detail: state.detail.clone(),
    }
}

fn kind_of(failure: &SshFailure) -> ExitKind {
    match failure {
        SshFailure::NeedsInteractiveAuth(_) => ExitKind::NeedsInteractiveAuth,
        _ => ExitKind::Other,
    }
}

fn answers_health(local: &std::path::Path) -> bool {
    let Ok(mut stream) = UnixStream::connect(local) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(PROOF_WAIT));
    let _ = stream.set_write_timeout(Some(PROOF_WAIT));
    if stream
        .write_all(b"GET /health HTTP/1.1\r\nHost: nessa\r\nConnection: close\r\n\r\n")
        .is_err()
    {
        return false;
    }
    let mut head = [0u8; 12];
    stream.read_exact(&mut head).is_ok() && head.starts_with(b"HTTP/1.") && &head[9..12] == b"200"
}

fn run_master(
    spec: ForwardSpec,
    forward: u64,
    generation: u64,
    slot: Arc<MasterSlot>,
    notices: Sender<Notice>,
) {
    let failed = |kind, detail: String| Notice::Failed {
        generation,
        kind,
        detail,
    };
    let names = match ForwardNames::new(
        &spec.socket_dir,
        OwnerKind::App,
        std::process::id(),
        forward,
        &spec.gateway_id,
        generation,
    ) {
        Ok(names) => names,
        Err(error) => {
            let _ = notices.send(failed(ExitKind::Other, error.to_string()));
            return;
        }
    };
    let master = match Master::start_in(
        slot.clone(),
        &spec.program,
        &spec.alias,
        names,
        MASTER_START,
    ) {
        Ok(master) => master,
        Err(failure) => {
            let _ = notices.send(failed(kind_of(&failure), failure.to_string()));
            return;
        }
    };
    let proven = master
        .gateway_socket()
        .and_then(|socket| master.forward(&socket).map(|local| local.to_path_buf()))
        .and_then(|local| {
            if answers_health(&local) {
                Ok(local)
            } else {
                Err(SshFailure::Lost(
                    "the host's gateway did not answer through the forward".into(),
                ))
            }
        });
    let local = match proven {
        Ok(local) => local,
        Err(failure) => {
            master.stop();
            let _ = notices.send(failed(kind_of(&failure), failure.to_string()));
            return;
        }
    };
    if slot.stopped() {
        master.stop();
        let _ = notices.send(failed(ExitKind::Other, "stopped".into()));
        return;
    }
    let _ = notices.send(Notice::Ready { generation, local });
    let mut master = master;
    loop {
        if slot.stopped() {
            master.stop();
            let _ = notices.send(failed(ExitKind::Other, "stopped".into()));
            return;
        }
        if !master.alive() {
            let said = master.said_after_exit();
            let failure = SshFailure::read(said);
            let _ = notices.send(failed(ExitKind::Other, failure.to_string()));
            return;
        }
        clock::sleep(WATCH);
    }
}

fn after(delay: Duration, notices: Sender<Notice>, event: Event) {
    std::thread::spawn(move || {
        clock::sleep(delay);
        let _ = notices.send(Notice::Owner(event));
    });
}

impl HeldForward {
    pub fn hold(spec: ForwardSpec, watcher: Watcher) -> std::io::Result<Self> {
        let listener = HeldListener::bind(spec.port)?;
        let address = listener.address();
        let forward = NEXT_FORWARD.fetch_add(1, Ordering::Relaxed);
        let state = Arc::new(Mutex::new(State {
            owner: Owner::default(),
            detail: None,
            seq: 0,
            slots: HashMap::new(),
            listener: Some(listener),
        }));
        let (notices, inbox) = channel::<Notice>();
        let removed = Arc::new((Mutex::new(false), Condvar::new()));
        {
            let ended = removed.clone();
            let (spec, state, notices) = (spec.clone(), state.clone(), notices.clone());
            let held = Held {
                spec,
                forward,
                address,
            };
            std::thread::spawn(move || {
                for notice in inbox {
                    if drive(&held, &state, &notices, notice, &watcher) {
                        break;
                    }
                }
                let (done, wake) = &*ended;
                if let Ok(mut done) = done.lock() {
                    *done = true;
                }
                wake.notify_all();
            });
        }
        let forward = Self {
            spec,
            forward,
            address,
            notices,
            state,
            removed,
        };
        forward.send(Event::Start);
        Ok(forward)
    }

    fn send(&self, event: Event) {
        let _ = self.notices.send(Notice::Owner(event));
    }

    pub fn number(&self) -> u64 {
        self.forward
    }

    pub fn address(&self) -> SocketAddr {
        self.address
    }

    pub fn view(&self) -> ForwardView {
        let state = self.state.lock().expect("the forward's state");
        view(&self.spec, self.forward, self.address, &state)
    }

    pub fn retry(&self) {
        self.send(Event::Retry);
        self.send(Event::Start);
    }

    pub fn remove(&self) {
        self.send(Event::Remove);
    }

    pub fn kill(&self) {
        let _ = self.notices.send(Notice::Kill { generation: None });
    }

    pub fn wait_removed(&self, within: Duration) -> bool {
        let (done, wake) = &*self.removed;
        let Ok(done) = done.lock() else {
            return false;
        };
        wake.wait_timeout_while(done, within, |done| !*done)
            .map(|(done, _)| *done)
            .unwrap_or(false)
    }
}

struct Held {
    spec: ForwardSpec,
    forward: u64,
    address: SocketAddr,
}

impl Drop for HeldForward {
    fn drop(&mut self) {
        self.send(Event::Remove);
    }
}

fn drive(
    this: &Held,
    state: &Arc<Mutex<State>>,
    notices: &Sender<Notice>,
    notice: Notice,
    watcher: &Watcher,
) -> bool {
    let Ok(mut held) = state.lock() else {
        return true;
    };
    let (event, local) = match notice {
        Notice::Kill { generation } => {
            for (each, slot) in &held.slots {
                if generation.is_none_or(|generation| generation == *each) {
                    slot.kill();
                }
            }
            return false;
        }
        Notice::Owner(event) => (event, None),
        Notice::Ready { generation, local } => (Event::Ready { generation }, Some(local)),
        Notice::Failed {
            generation,
            kind,
            detail,
        } => {
            if generation == held.owner.generation() && held.owner.phase().master_may_live() {
                held.detail = Some(detail);
            }
            held.slots.remove(&generation);
            (Event::Exited { generation, kind }, None)
        }
    };
    let before = held.owner.phase();
    let effects = held.owner.step(event);
    let phase = held.owner.phase();
    for effect in effects {
        match effect {
            Effect::Spawn { generation } => {
                let slot = MasterSlot::new();
                held.slots.insert(generation, slot.clone());
                let (spec, forward, notices) = (this.spec.clone(), this.forward, notices.clone());
                std::thread::spawn(move || run_master(spec, forward, generation, slot, notices));
            }
            Effect::StopMaster { generation } => {
                if let Some(slot) = held.slots.get(&generation) {
                    slot.stop();
                }
            }
            Effect::TimeStart { generation, within } => {
                after(within, notices.clone(), Event::StartTimedOut { generation })
            }
            Effect::Wait {
                generation,
                after: delay,
            } => after(delay, notices.clone(), Event::WaitEnded { generation }),
            Effect::Unbind => {
                if let Some(listener) = held.listener.take() {
                    listener.close();
                }
            }
        }
    }
    if matches!(phase, Phase::Removing | Phase::Lost) && before != phase {
        let generation = (phase == Phase::Lost).then(|| held.owner.generation());
        let notices = notices.clone();
        let within = this.spec.stop_within;
        std::thread::spawn(move || {
            clock::sleep(within);
            let _ = notices.send(Notice::Kill { generation });
        });
    }
    if phase == Phase::Up && before != Phase::Up {
        held.detail = None;
        if let (Some(listener), Some(local)) = (held.listener.as_ref(), local) {
            listener.up(local, held.owner.generation());
        }
    } else if phase != Phase::Up && before == Phase::Up {
        if let Some(listener) = held.listener.as_ref() {
            listener.down();
        }
    }
    if phase != before || matches!(event, Event::Exited { .. }) {
        held.seq += 1;
        watcher(&view(&this.spec, this.forward, this.address, &held));
    }
    phase == Phase::Removed
}
