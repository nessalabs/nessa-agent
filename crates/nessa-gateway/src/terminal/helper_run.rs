use super::batch::BatchSlot;
use super::engine::{GhosttyEngine, PumpCommand, SessionPump};
use super::helper_socket::{bind, same_user};
use super::ipc::{self, HelperMessage};
use super::parent_death;
use super::{EngineEvents, Processes, ProgramStatus, ResumeChange, SystemProcesses, ViewKey};
use pty_runtime::Runtime;
use std::collections::{HashMap, VecDeque};
use std::io::BufReader;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;

struct Outbox {
    items: Mutex<VecDeque<Item>>,
    wake: Condvar,
}

enum Item {
    Control(HelperMessage),
    View {
        id: String,
        connection: u64,
        view: String,
        slot: Arc<BatchSlot>,
    },
}

impl Outbox {
    fn push(&self, item: Item) {
        self.items
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push_back(item);
        self.wake.notify_one();
    }

    fn pop(&self) -> Item {
        let mut items = self
            .items
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        loop {
            if let Some(item) = items.pop_front() {
                return item;
            }
            items = self
                .wake
                .wait(items)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
        }
    }
}

struct HelperEvents {
    outbox: Arc<Outbox>,
}

impl EngineEvents for HelperEvents {
    fn exited(&self, terminal: &str, status: Option<i32>, program_status: Option<ProgramStatus>) {
        self.outbox.push(Item::Control(HelperMessage::Exited {
            id: terminal.to_owned(),
            status,
            program_status,
        }));
    }

    fn program_status(&self, terminal: &str, status: Option<ProgramStatus>) {
        self.outbox
            .push(Item::Control(HelperMessage::ProgramStatus {
                id: terminal.to_owned(),
                status,
            }));
    }

    fn resume(&self, terminal: &str, change: ResumeChange) {
        self.outbox.push(Item::Control(HelperMessage::Resume {
            id: terminal.to_owned(),
            change,
        }));
    }

    fn processes(&self) -> Arc<dyn Processes> {
        Arc::new(SystemProcesses)
    }
}

struct Args {
    socket: PathBuf,
    parent: u32,
    generation: u64,
}

pub fn engine_main() {
    let Some(args) = arguments() else {
        std::process::exit(2);
    };
    parent_death::arm(args.parent);
    let runtime = match Runtime::new(
        vec![PathBuf::from("/")],
        pty_runtime::RuntimeOptions {
            max_sessions: 64,
            replay_bytes: 1024 * 1024,
            ..Default::default()
        },
    ) {
        Ok(runtime) => Arc::new(runtime),
        Err(_) => std::process::exit(1),
    };
    let engine = Arc::new(GhosttyEngine::new(Arc::clone(&runtime)));
    let listener = match bind(&args.socket) {
        Ok(listener) => listener,
        Err(_) => std::process::exit(1),
    };
    let main = unsafe { libc::pthread_self() };
    let generation = args.generation;
    let _worker: JoinHandle<()> = std::thread::Builder::new()
        .name("terminal-helper".into())
        .spawn(move || serve(listener, engine, generation, main))
        .unwrap_or_else(|_| std::process::exit(1));
    parent_death::wait();
    runtime.shutdown();
}

fn arguments() -> Option<Args> {
    let mut socket = None;
    let mut parent = None;
    let mut generation = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--socket" => socket = args.next().map(PathBuf::from),
            "--parent" => parent = args.next().and_then(|value| value.parse().ok()),
            "--generation" => generation = args.next().and_then(|value| value.parse().ok()),
            _ => {}
        }
    }
    Some(Args {
        socket: socket?,
        parent: parent?,
        generation: generation?,
    })
}

fn serve(
    listener: std::os::unix::net::UnixListener,
    engine: Arc<GhosttyEngine>,
    generation: u64,
    main: libc::pthread_t,
) {
    let Ok((stream, _)) = listener.accept() else {
        return;
    };
    if !same_user(&stream) {
        return;
    }
    let Ok(writer) = stream.try_clone() else {
        return;
    };
    let outbox = Arc::new(Outbox {
        items: Mutex::new(VecDeque::new()),
        wake: Condvar::new(),
    });
    let sessions: Arc<Mutex<HashMap<String, SessionPump>>> = Arc::new(Mutex::new(HashMap::new()));
    outbox.push(Item::Control(HelperMessage::Ready));
    let writing = Arc::clone(&outbox);
    let pumps = Arc::clone(&sessions);
    std::thread::Builder::new()
        .name("terminal-helper-write".into())
        .spawn(move || write_frames(writer, generation, writing, pumps, main))
        .ok();
    let mut reader = BufReader::new(stream);
    while let Ok(envelope) = ipc::read_frame(&mut reader) {
        if envelope.generation != generation {
            continue;
        }
        if matches!(envelope.message, HelperMessage::Shutdown) {
            wake_main(main);
            return;
        }
        dispatch(&engine, &sessions, &outbox, envelope.message);
    }
}

fn wake_main(main: libc::pthread_t) {
    parent_death::wake(main);
}

fn write_frames(
    mut writer: UnixStream,
    generation: u64,
    outbox: Arc<Outbox>,
    sessions: Arc<Mutex<HashMap<String, SessionPump>>>,
    main: libc::pthread_t,
) {
    loop {
        match outbox.pop() {
            Item::Control(HelperMessage::Shutdown) => {
                let _ = ipc::write_frame(&mut writer, generation, &HelperMessage::Shutdown);
                wake_main(main);
                return;
            }
            Item::Control(message) => {
                if ipc::write_frame(&mut writer, generation, &message).is_err() {
                    wake_main(main);
                    return;
                }
            }
            Item::View {
                id,
                connection,
                view,
                slot,
            } => {
                let Some(messages) = slot.take() else {
                    continue;
                };
                for text in messages {
                    let Some(raw) = ipc::raw_message(text) else {
                        continue;
                    };
                    let message = HelperMessage::Output {
                        id: id.clone(),
                        connection,
                        view: view.clone(),
                        messages: vec![raw],
                    };
                    if ipc::encode(generation, &message).is_err() {
                        if let Some(pump) = sessions
                            .lock()
                            .unwrap_or_else(|poisoned| poisoned.into_inner())
                            .get(&id)
                        {
                            pump.send(PumpCommand::Fail);
                        }
                        break;
                    }
                    if ipc::write_frame(&mut writer, generation, &message).is_err() {
                        wake_main(main);
                        return;
                    }
                }
            }
        }
    }
}

fn pumps(
    sessions: &Mutex<HashMap<String, SessionPump>>,
) -> std::sync::MutexGuard<'_, HashMap<String, SessionPump>> {
    sessions
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn dispatch(
    engine: &GhosttyEngine,
    sessions: &Mutex<HashMap<String, SessionPump>>,
    outbox: &Arc<Outbox>,
    message: HelperMessage,
) {
    match message {
        HelperMessage::Open { id, spec } => {
            let events = Arc::new(HelperEvents {
                outbox: Arc::clone(outbox),
            });
            match engine.spawn_session(&id, &spec, events) {
                Ok(pump) => {
                    pumps(sessions).insert(id.clone(), pump);
                    outbox.push(Item::Control(HelperMessage::Opened { id }));
                }
                Err(error) => {
                    outbox.push(Item::Control(HelperMessage::OpenFailed {
                        id,
                        reason: format!("{error:?}"),
                    }));
                }
            }
        }
        HelperMessage::Attach {
            id,
            connection,
            view,
        } => {
            let slot = BatchSlot::new();
            let queued = Arc::downgrade(&slot);
            let target = Arc::clone(outbox);
            let session = id.clone();
            let view_id = view.clone();
            slot.on_push(Arc::new(move || {
                let Some(slot) = queued.upgrade() else {
                    return;
                };
                target.push(Item::View {
                    id: session.clone(),
                    connection,
                    view: view_id.clone(),
                    slot,
                });
            }));
            send(
                sessions,
                &id,
                PumpCommand::Attach {
                    key: ViewKey { connection, view },
                    slot,
                },
            );
        }
        HelperMessage::Detach {
            id,
            connection,
            view,
        } => {
            send(
                sessions,
                &id,
                PumpCommand::Detach {
                    key: ViewKey { connection, view },
                },
            );
        }
        HelperMessage::Input { id, bytes } => send(sessions, &id, PumpCommand::Input(bytes)),
        HelperMessage::Resize { id, cols, rows } => {
            if let Some(size) = super::GridSize::new(u64::from(cols), u64::from(rows)) {
                send(sessions, &id, PumpCommand::Resize(size));
            }
        }
        HelperMessage::History {
            id,
            connection,
            view,
            start,
            count,
        } => send(
            sessions,
            &id,
            PumpCommand::History {
                key: ViewKey { connection, view },
                start,
                count,
            },
        ),
        HelperMessage::Saturated {
            id,
            connection,
            view,
        } => {
            send(
                sessions,
                &id,
                PumpCommand::Saturated {
                    key: ViewKey { connection, view },
                },
            );
        }
        HelperMessage::Close { id } => {
            if let Some(pump) = pumps(sessions).remove(&id) {
                pump.send(PumpCommand::Close);
            }
        }
        _ => {}
    }
}

fn send(sessions: &Mutex<HashMap<String, SessionPump>>, id: &str, command: PumpCommand) {
    if let Some(pump) = pumps(sessions).get(id) {
        pump.send(command);
    }
}
