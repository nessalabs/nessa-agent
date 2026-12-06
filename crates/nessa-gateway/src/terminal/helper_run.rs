use super::batch::BatchSlot;
use super::engine::{GhosttyEngine, PumpCommand, SessionPump};
use super::helper_socket::{bind, same_user};
use super::ipc::{self, HelperMessage, InventoryResume, InventorySession, SessionLife};
use super::{
    EngineEvents, Processes, ProgramStatus, ResumeChange, StartSpec, SystemProcesses, ViewKey,
};
use pty_runtime::Runtime;
use std::collections::{HashMap, VecDeque};
use std::io::{BufReader, Read};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};

struct Outbox {
    items: Mutex<VecDeque<Item>>,
    wake: Condvar,
}

enum Item {
    Stop,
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

    #[cfg(test)]
    fn try_pop(&self) -> Option<Item> {
        self.items
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .pop_front()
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

struct Record {
    pump: Option<SessionPump>,
    spec: StartSpec,
    life: SessionLife,
    program_status: Option<ProgramStatus>,
    resume: InventoryResume,
    resume_revision: u64,
}

struct Link {
    slot: Mutex<LinkSlot>,
    retain: AtomicBool,
    #[cfg(test)]
    before_send: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
}

struct LinkSlot {
    outbox: Option<Arc<Outbox>>,
}

impl Link {
    fn new(retain: bool) -> Self {
        Self {
            slot: Mutex::new(LinkSlot { outbox: None }),
            retain: AtomicBool::new(retain),
            #[cfg(test)]
            before_send: Mutex::new(None),
        }
    }

    fn publish(
        &self,
        records: &Mutex<HashMap<String, Record>>,
        generation: u64,
        outbox: Arc<Outbox>,
    ) {
        let records = records
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let pages = snapshot(generation, &records);
        let mut slot = self
            .slot
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        outbox.push(Item::Control(HelperMessage::Ready));
        for page in pages {
            outbox.push(Item::Control(page));
        }
        slot.outbox = Some(outbox);
    }

    fn clear(&self) {
        self.slot
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .outbox = None;
    }

    fn send(&self, message: HelperMessage) {
        #[cfg(test)]
        {
            let hook = self
                .before_send
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .clone();
            if let Some(hook) = hook {
                hook();
            }
        }
        let slot = self
            .slot
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(outbox) = &slot.outbox {
            outbox.push(Item::Control(message));
        }
    }
}

struct HelperEvents {
    records: Arc<Mutex<HashMap<String, Record>>>,
    link: Arc<Link>,
}

impl HelperEvents {
    fn send(&self, message: HelperMessage) {
        self.link.send(message);
    }
}

impl EngineEvents for HelperEvents {
    fn exited(&self, terminal: &str, status: Option<i32>, program_status: Option<ProgramStatus>) {
        let mut records = self
            .records
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(record) = records.get_mut(terminal) {
            record.life = SessionLife::Exited { status };
            record.program_status = program_status.clone();
        }
        self.send(HelperMessage::Exited {
            id: terminal.to_owned(),
            status,
            program_status,
        });
    }

    fn program_status(&self, terminal: &str, status: Option<ProgramStatus>) {
        let mut records = self
            .records
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(record) = records.get_mut(terminal) {
            record.program_status = status.clone();
        }
        self.send(HelperMessage::ProgramStatus {
            id: terminal.to_owned(),
            status,
        });
    }

    fn resume(&self, terminal: &str, change: ResumeChange, _revision: u64) {
        let mut records = self
            .records
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let revision = match records.get_mut(terminal) {
            None => None,
            Some(record) => note_resume(record, self.link.retain.load(Ordering::Acquire), &change)
                .then_some(record.resume_revision),
        };
        if let Some(revision) = revision {
            self.send(HelperMessage::Resume {
                id: terminal.to_owned(),
                change,
                token: 0,
                revision,
            });
        }
    }

    fn thread_ended(&self, terminal: &str) {
        let mut records = self
            .records
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        records.remove(terminal);
        self.send(HelperMessage::ThreadEnded {
            id: terminal.to_owned(),
        });
    }

    fn processes(&self) -> Arc<dyn Processes> {
        Arc::new(SystemProcesses)
    }
}

pub fn engine_main() {
    let Some(socket) = socket_argument() else {
        std::process::exit(2);
    };
    let generation = fresh_generation();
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
    let listener = match bind(&socket) {
        Ok(listener) => listener,
        Err(_) => std::process::exit(1),
    };
    let records = Arc::new(Mutex::new(HashMap::new()));
    let link = Arc::new(Link::new(true));
    serve(listener, engine, generation, records, link);
    runtime.shutdown();
}

fn socket_argument() -> Option<PathBuf> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--socket" {
            return args.next().map(PathBuf::from);
        }
    }
    None
}

fn fresh_generation() -> u64 {
    let mut bytes = [0u8; 8];
    if let Ok(mut file) = std::fs::File::open("/dev/urandom") {
        let _ = file.read_exact(&mut bytes);
    }
    let generation = u64::from_ne_bytes(bytes);
    if generation == 0 {
        1
    } else {
        generation
    }
}

fn serve(
    listener: std::os::unix::net::UnixListener,
    engine: Arc<GhosttyEngine>,
    generation: u64,
    records: Arc<Mutex<HashMap<String, Record>>>,
    link: Arc<Link>,
) {
    loop {
        let Ok((stream, _)) = listener.accept() else {
            return;
        };
        if !same_user(&stream) {
            continue;
        }
        let Ok(writer) = stream.try_clone() else {
            continue;
        };
        let outbox = Arc::new(Outbox {
            items: Mutex::new(VecDeque::new()),
            wake: Condvar::new(),
        });
        let writing = Arc::clone(&outbox);
        let pumps = Arc::clone(&records);
        std::thread::Builder::new()
            .name("terminal-helper-write".into())
            .spawn(move || write_frames(writer, generation, writing, pumps))
            .ok();
        link.publish(&records, generation, Arc::clone(&outbox));
        let mut reader = BufReader::new(stream);
        let mut views: HashMap<String, Vec<ViewKey>> = HashMap::new();
        while let Ok(envelope) = ipc::read_frame(&mut reader) {
            if envelope.generation != generation {
                continue;
            }
            if matches!(envelope.message, HelperMessage::Shutdown) {
                outbox.push(Item::Stop);
                return;
            }
            dispatch(
                &engine,
                &records,
                &link,
                &outbox,
                &mut views,
                envelope.message,
            );
        }
        detach_views(&records, &views);
        link.clear();
        outbox.push(Item::Stop);
    }
}

fn snapshot(generation: u64, records: &HashMap<String, Record>) -> Vec<HelperMessage> {
    ipc::inventory_pages(
        generation,
        records
            .iter()
            .map(|(id, record)| InventorySession {
                id: id.clone(),
                spec: record.spec.clone(),
                life: record.life.clone(),
                program_status: record.program_status.clone(),
                resume: record.resume.clone(),
                resume_revision: record.resume_revision,
            })
            .collect(),
    )
}

#[cfg(test)]
fn inventory(generation: u64, records: &Mutex<HashMap<String, Record>>) -> Vec<HelperMessage> {
    let records = records
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    snapshot(generation, &records)
}

fn detach_views(records: &Mutex<HashMap<String, Record>>, views: &HashMap<String, Vec<ViewKey>>) {
    for (id, keys) in views {
        for key in keys {
            send(
                records,
                id,
                PumpCommand::Detach {
                    key: ViewKey {
                        connection: key.connection,
                        view: key.view.clone(),
                    },
                },
            );
        }
    }
}

fn write_frames(
    mut writer: UnixStream,
    generation: u64,
    outbox: Arc<Outbox>,
    sessions: Arc<Mutex<HashMap<String, Record>>>,
) {
    loop {
        match outbox.pop() {
            Item::Stop => return,
            Item::Control(message) => match ipc::write_frame(&mut writer, generation, &message) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::InvalidData => {
                    if let Some(id) = ipc::session_id(&message) {
                        let id = id.to_owned();
                        if let Some(record) = sessions
                            .lock()
                            .unwrap_or_else(|poisoned| poisoned.into_inner())
                            .get(&id)
                        {
                            if let Some(pump) = &record.pump {
                                pump.send(PumpCommand::Fail);
                            }
                        }
                    } else {
                        return;
                    }
                }
                Err(_) => return,
            },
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
                        if let Some(record) = sessions
                            .lock()
                            .unwrap_or_else(|poisoned| poisoned.into_inner())
                            .get(&id)
                        {
                            if let Some(pump) = &record.pump {
                                pump.send(PumpCommand::Fail);
                            }
                        }
                        break;
                    }
                    if ipc::write_frame(&mut writer, generation, &message).is_err() {
                        return;
                    }
                }
            }
        }
    }
}

fn pumps(
    sessions: &Mutex<HashMap<String, Record>>,
) -> std::sync::MutexGuard<'_, HashMap<String, Record>> {
    sessions
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn dispatch(
    engine: &GhosttyEngine,
    sessions: &Arc<Mutex<HashMap<String, Record>>>,
    link: &Arc<Link>,
    outbox: &Arc<Outbox>,
    views: &mut HashMap<String, Vec<ViewKey>>,
    message: HelperMessage,
) {
    match message {
        HelperMessage::Open { id, spec } => {
            let spec = *spec;
            if !begin_record(sessions, &id, spec.clone()) {
                outbox.push(Item::Control(HelperMessage::OpenFailed {
                    id,
                    reason: "already open".into(),
                }));
                return;
            }
            let events = Arc::new(HelperEvents {
                records: Arc::clone(sessions),
                link: Arc::clone(link),
            });
            match engine.spawn_session(&id, &spec, events) {
                Ok(pump) => {
                    store_pump(sessions, &id, pump);
                    outbox.push(Item::Control(HelperMessage::Opened { id }));
                }
                Err(error) => {
                    pumps(sessions).remove(&id);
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
            let slot = enqueue_view(outbox, id.clone(), connection, view.clone());
            views.entry(id.clone()).or_default().push(ViewKey {
                connection,
                view: view.clone(),
            });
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
            if let Some(keys) = views.get_mut(&id) {
                keys.retain(|key| key.connection != connection || key.view != view);
            }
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
                record_resize(sessions, &id, size);
            }
        }
        HelperMessage::Rename { id, title, token } => {
            if record_title(sessions, &id, title.clone()) {
                outbox.push(Item::Control(HelperMessage::Renamed { id, token, title }));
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
        HelperMessage::Close { id, token } => {
            views.remove(&id);
            let pump = pumps(sessions).remove(&id).and_then(|record| record.pump);
            if let Some(pump) = pump {
                pump.send(PumpCommand::Close);
            }
            outbox.push(Item::Control(HelperMessage::Closed { id, token }));
        }
        HelperMessage::ForgetResume {
            id,
            token,
            revision,
        } => forget_resume(sessions, link, id, token, revision),
        HelperMessage::Retain { enabled, token } => {
            set_retention(sessions, link, enabled);
            link.send(HelperMessage::Retained { enabled, token });
        }
        _ => {}
    }
}

fn begin_record(sessions: &Mutex<HashMap<String, Record>>, id: &str, spec: StartSpec) -> bool {
    let mut records = pumps(sessions);
    if records.contains_key(id) {
        return false;
    }
    records.insert(
        id.to_owned(),
        Record {
            pump: None,
            spec,
            life: SessionLife::Running,
            program_status: None,
            resume: InventoryResume::Unset,
            resume_revision: 0,
        },
    );
    true
}

fn store_pump(sessions: &Mutex<HashMap<String, Record>>, id: &str, pump: SessionPump) {
    if let Some(record) = pumps(sessions).get_mut(id) {
        record.pump = Some(pump);
    }
}

fn record_resize(
    sessions: &Mutex<HashMap<String, Record>>,
    id: &str,
    size: super::GridSize,
) -> bool {
    let mut records = pumps(sessions);
    let Some(record) = records.get_mut(id) else {
        return false;
    };
    let Some(pump) = &record.pump else {
        return false;
    };
    if !pump.send(PumpCommand::Resize(size)) {
        return false;
    }
    record.spec.size = size;
    true
}

fn record_title(sessions: &Mutex<HashMap<String, Record>>, id: &str, title: String) -> bool {
    let mut records = pumps(sessions);
    let Some(record) = records.get_mut(id) else {
        return false;
    };
    let Some(identity) = record.spec.identity.as_mut() else {
        return false;
    };
    identity.title = title;
    true
}

fn note_resume(record: &mut Record, retain: bool, change: &super::ResumeChange) -> bool {
    match change {
        super::ResumeChange::Saved(_) if !retain => false,
        super::ResumeChange::Saved(saved) => {
            record.resume_revision = record.resume_revision.saturating_add(1);
            record.resume = InventoryResume::Saved {
                record: saved.clone(),
            };
            true
        }
        super::ResumeChange::Forget => {
            record.resume = InventoryResume::Forgotten;
            true
        }
    }
}

fn enqueue_view(outbox: &Arc<Outbox>, id: String, connection: u64, view: String) -> Arc<BatchSlot> {
    let slot = BatchSlot::new();
    let queued = Arc::downgrade(&slot);
    let target = Arc::downgrade(outbox);
    slot.on_push(Arc::new(move || {
        let Some(slot) = queued.upgrade() else {
            return;
        };
        let Some(target) = target.upgrade() else {
            return;
        };
        target.push(Item::View {
            id: id.clone(),
            connection,
            view: view.clone(),
            slot,
        });
    }));
    slot
}

fn forget_resume(
    sessions: &Mutex<HashMap<String, Record>>,
    link: &Link,
    id: String,
    token: u64,
    revision: Option<u64>,
) {
    let mut records = pumps(sessions);
    let reported = if let Some(record) = records.get_mut(&id) {
        let newer = revision.is_some_and(|expected| record.resume_revision != expected);
        if !newer {
            record.resume = InventoryResume::Forgotten;
        }
        record.resume_revision
    } else {
        0
    };
    link.send(HelperMessage::Resume {
        id,
        change: super::ResumeChange::Forget,
        token,
        revision: reported,
    });
}

fn set_retention(_sessions: &Mutex<HashMap<String, Record>>, link: &Link, enabled: bool) {
    link.retain.store(enabled, Ordering::Release);
}

fn send(sessions: &Mutex<HashMap<String, Record>>, id: &str, command: PumpCommand) {
    if let Some(record) = pumps(sessions).get(id) {
        if let Some(pump) = &record.pump {
            pump.send(command);
        }
    }
}

#[cfg(test)]
mod record_order {
    use super::{
        begin_record, inventory, record_resize, record_title, set_retention, store_pump,
        HelperEvents, HelperMessage, Link, SessionLife,
    };
    use crate::terminal::{AcceptedRecord, EngineEvents, GridSize, ResumeChange, TerminalKind};
    use std::collections::HashMap;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Barrier, Mutex};

    #[test]
    fn a_queued_view_does_not_keep_the_outbox() {
        let outbox = Arc::new(super::Outbox {
            items: Mutex::new(std::collections::VecDeque::new()),
            wake: std::sync::Condvar::new(),
        });
        let weak = Arc::downgrade(&outbox);
        let slot = super::enqueue_view(&outbox, "t".into(), 1, "pane".into());
        assert!(slot.try_push(vec!["frame".into()]));
        drop(slot);
        drop(outbox);
        assert!(weak.upgrade().is_none());
    }

    #[test]
    fn an_exit_before_the_pump_is_stored_stays_exited() {
        let records = Arc::new(Mutex::new(HashMap::new()));
        let link = Arc::new(Link::new(true));
        assert!(begin_record(
            &records,
            "t",
            crate::terminal::StartSpec {
                folder: PathBuf::from("/tmp"),
                shell: PathBuf::from("/bin/sh"),
                kind: TerminalKind::Shell,
                size: GridSize { cols: 80, rows: 24 },
                resume_token: None,
                resume: None,
                identity: None,
            },
        ));
        HelperEvents {
            records: Arc::clone(&records),
            link,
        }
        .exited("t", Some(9), None);
        store_pump(&records, "t", super::SessionPump::inert());
        let life = records.lock().unwrap().get("t").unwrap().life.clone();
        assert_eq!(life, SessionLife::Exited { status: Some(9) });
        assert!(records.lock().unwrap().get("t").unwrap().pump.is_some());
    }

    #[test]
    fn a_pump_that_ends_is_absent_from_the_next_inventory() {
        let records = Arc::new(Mutex::new(HashMap::new()));
        let link = Arc::new(Link::new(true));
        assert!(begin_record(&records, "t", spec(None)));
        store_pump(&records, "t", super::SessionPump::open());
        let events = HelperEvents {
            records: Arc::clone(&records),
            link,
        };
        events.thread_ended("t");
        let pages = inventory(1, &records);
        assert!(pages.iter().all(|page| match page {
            HelperMessage::Inventory {
                sessions, omitted, ..
            } => {
                sessions.iter().all(|session| session.id != "t")
                    && !omitted.iter().any(|id| id == "t")
            }
            _ => false,
        }));
        assert!(records.lock().unwrap().get("t").is_none());
    }

    #[test]
    fn a_program_that_exited_while_its_pump_serves_the_screen_stays_in_the_inventory() {
        let records = Arc::new(Mutex::new(HashMap::new()));
        let link = Arc::new(Link::new(true));
        assert!(begin_record(&records, "t", spec(None)));
        store_pump(&records, "t", super::SessionPump::open());
        HelperEvents {
            records: Arc::clone(&records),
            link,
        }
        .exited("t", Some(0), None);
        let pages = inventory(1, &records);
        let HelperMessage::Inventory { sessions, .. } = &pages[0] else {
            panic!("snapshot");
        };
        assert_eq!(sessions[0].life, SessionLife::Exited { status: Some(0) });
        assert!(records.lock().unwrap().get("t").unwrap().pump.is_some());
    }

    fn spec(title: Option<&str>) -> crate::terminal::StartSpec {
        crate::terminal::StartSpec {
            folder: PathBuf::from("/tmp"),
            shell: PathBuf::from("/bin/sh"),
            kind: TerminalKind::Shell,
            size: GridSize { cols: 80, rows: 24 },
            resume_token: None,
            resume: None,
            identity: title.map(|title| crate::terminal::SessionIdentity {
                organization: "org".into(),
                principal: "ada".into(),
                request_id: "r".into(),
                title: title.into(),
                channel_id: None,
                conversation_id: None,
                runs_on: "here".into(),
                started_at_ms: 1,
            }),
        }
    }

    fn recorded_size(records: &Arc<Mutex<HashMap<String, super::Record>>>) -> GridSize {
        let pages = inventory(1, records);
        let HelperMessage::Inventory { sessions, .. } = &pages[0] else {
            panic!("snapshot");
        };
        sessions[0].spec.size
    }

    #[test]
    fn a_resize_the_pump_has_not_taken_leaves_the_recorded_size() {
        let records = Arc::new(Mutex::new(HashMap::new()));
        assert!(begin_record(&records, "t", spec(None)));
        let next = GridSize {
            cols: 120,
            rows: 30,
        };
        assert!(!record_resize(&records, "t", next));
        assert_eq!(recorded_size(&records), GridSize { cols: 80, rows: 24 });
        store_pump(&records, "t", super::SessionPump::inert());
        assert!(!record_resize(&records, "t", next));
        assert_eq!(recorded_size(&records), GridSize { cols: 80, rows: 24 });
        store_pump(&records, "t", super::SessionPump::open());
        assert!(record_resize(&records, "t", next));
        assert_eq!(recorded_size(&records), next);
    }

    #[test]
    fn a_rename_writes_the_title_the_next_snapshot_carries() {
        let records = Arc::new(Mutex::new(HashMap::new()));
        assert!(begin_record(&records, "t", spec(Some("shell"))));
        assert!(begin_record(&records, "bare", spec(None)));
        assert!(!record_title(&records, "missing", "logs".into()));
        assert!(!record_title(&records, "bare", "logs".into()));
        assert!(record_title(&records, "t", "logs".into()));
        let pages = inventory(1, &records);
        let HelperMessage::Inventory { sessions, .. } = &pages[0] else {
            panic!("snapshot");
        };
        let session = sessions.iter().find(|session| session.id == "t").unwrap();
        assert_eq!(
            session
                .spec
                .identity
                .as_ref()
                .map(|identity| identity.title.as_str()),
            Some("logs")
        );
    }

    fn saved(argv: &str) -> ResumeChange {
        ResumeChange::Saved(AcceptedRecord {
            pid: 7,
            started: None,
            uid: 1,
            argv: vec![argv.into()],
            cwd: None,
            owner_cwd: None,
            time: 1,
        })
    }

    #[test]
    fn a_save_while_retention_is_off_does_not_become_saved() {
        let records = Arc::new(Mutex::new(HashMap::new()));
        let link = Arc::new(Link::new(true));
        assert!(begin_record(&records, "t", spec(None)));
        let events = HelperEvents {
            records: Arc::clone(&records),
            link: Arc::clone(&link),
        };
        events.resume("t", saved("nvim"), 0);
        set_retention(&records, &link, false);
        events.resume("t", saved("vim"), 0);
        let pages = inventory(1, &records);
        let HelperMessage::Inventory { sessions, .. } = &pages[0] else {
            panic!("snapshot");
        };
        match &sessions[0].resume {
            crate::terminal::ipc::InventoryResume::Saved { record } => {
                assert_eq!(record.argv, vec!["nvim".to_owned()]);
            }
            other => panic!("retention off left the earlier save, got {other:?}"),
        }
        set_retention(&records, &link, true);
        events.resume("t", saved("vim"), 0);
        let pages = inventory(1, &records);
        let HelperMessage::Inventory { sessions, .. } = &pages[0] else {
            panic!("snapshot");
        };
        assert!(matches!(
            sessions[0].resume,
            crate::terminal::ipc::InventoryResume::Saved { .. }
        ));
    }

    fn published(
        records: &Mutex<HashMap<String, super::Record>>,
        link: &Link,
    ) -> Arc<super::Outbox> {
        let outbox = Arc::new(super::Outbox {
            items: Mutex::new(std::collections::VecDeque::new()),
            wake: std::sync::Condvar::new(),
        });
        link.publish(records, 1, Arc::clone(&outbox));
        outbox
    }

    fn queued(outbox: &super::Outbox) -> Vec<HelperMessage> {
        let mut messages = Vec::new();
        while let Some(item) = outbox.try_pop() {
            let super::Item::Control(message) = item else {
                panic!("view frame");
            };
            messages.push(message);
        }
        messages
    }

    fn resume_changes<'a>(messages: &'a [HelperMessage], id: &str) -> Vec<&'a ResumeChange> {
        messages
            .iter()
            .filter_map(|message| match message {
                HelperMessage::Resume {
                    id: session,
                    change,
                    token: _,
                    revision: _,
                } if session == id => Some(change),
                _ => None,
            })
            .collect()
    }

    fn saved_after_forget(changes: &[&ResumeChange]) -> bool {
        let mut forgotten = false;
        for change in changes {
            match change {
                ResumeChange::Forget => forgotten = true,
                ResumeChange::Saved(_) if forgotten => return true,
                ResumeChange::Saved(_) => {}
            }
        }
        false
    }

    fn pass_during_save(link: &Link, forget: impl FnOnce() + Send + 'static, save: impl FnOnce()) {
        let barrier = Arc::new(Barrier::new(2));
        let once = Arc::new(AtomicBool::new(false));
        let wait = Arc::clone(&barrier);
        let first = Arc::clone(&once);
        *link.before_send.lock().unwrap() = Some(Arc::new(move || {
            if first.swap(true, Ordering::SeqCst) {
                return;
            }
            wait.wait();
        }));
        let passed = {
            let barrier = Arc::clone(&barrier);
            std::thread::spawn(move || {
                barrier.wait();
                forget();
            })
        };
        save();
        passed.join().unwrap();
    }

    #[test]
    fn a_save_notification_is_not_published_after_the_forget_that_passed_it() {
        let records = Arc::new(Mutex::new(HashMap::new()));
        let link = Arc::new(Link::new(true));
        let outbox = published(&records, &link);
        assert!(begin_record(&records, "t", spec(None)));
        let saving = Arc::clone(&records);
        let forgetting = Arc::clone(&records);
        let saved_link = Arc::clone(&link);
        let forgotten_link = Arc::clone(&link);
        pass_during_save(
            &link,
            move || super::forget_resume(&forgetting, &forgotten_link, "t".into(), 1, None),
            move || {
                HelperEvents {
                    records: saving,
                    link: saved_link,
                }
                .resume("t", saved("nvim"), 0);
            },
        );
        let messages = queued(&outbox);
        let changes = resume_changes(&messages, "t");
        assert!(!saved_after_forget(&changes), "{changes:?}");
        assert!(matches!(changes.first(), Some(ResumeChange::Saved(_))));
        assert!(matches!(changes.last(), Some(ResumeChange::Forget)));
        let pages = inventory(1, &records);
        let HelperMessage::Inventory { sessions, .. } = &pages[0] else {
            panic!("snapshot");
        };
        assert!(matches!(
            sessions[0].resume,
            crate::terminal::ipc::InventoryResume::Forgotten
        ));
    }

    #[test]
    fn a_forget_of_an_older_save_leaves_a_newer_one() {
        let records = Arc::new(Mutex::new(HashMap::new()));
        let link = Arc::new(Link::new(true));
        assert!(begin_record(&records, "t", spec(None)));
        let events = HelperEvents {
            records: Arc::clone(&records),
            link: Arc::clone(&link),
        };
        events.resume("t", saved("nvim"), 0);
        events.resume("t", saved("vim"), 0);
        super::forget_resume(&records, &link, "t".into(), 1, Some(1));
        let pages = inventory(1, &records);
        let HelperMessage::Inventory { sessions, .. } = &pages[0] else {
            panic!("snapshot");
        };
        match &sessions[0].resume {
            crate::terminal::ipc::InventoryResume::Saved { record } => {
                assert_eq!(record.argv, vec!["vim".to_owned()]);
                assert_eq!(record.time, 1);
            }
            other => panic!("newer save was forgotten: {other:?}"),
        }
        assert_eq!(sessions[0].resume_revision, 2);
        super::forget_resume(&records, &link, "t".into(), 2, Some(2));
        let pages = inventory(1, &records);
        let HelperMessage::Inventory { sessions, .. } = &pages[0] else {
            panic!("snapshot");
        };
        assert!(matches!(
            sessions[0].resume,
            crate::terminal::ipc::InventoryResume::Forgotten
        ));
    }

    #[test]
    fn turning_retention_off_does_not_forget_a_save_already_taken() {
        let records = Arc::new(Mutex::new(HashMap::new()));
        let link = Arc::new(Link::new(true));
        let outbox = published(&records, &link);
        assert!(begin_record(&records, "kept", spec(None)));
        assert!(begin_record(&records, "live", spec(None)));
        HelperEvents {
            records: Arc::clone(&records),
            link: Arc::clone(&link),
        }
        .resume("kept", saved("nvim"), 0);
        let saving = Arc::clone(&records);
        let saved_link = Arc::clone(&link);
        let forgetting = Arc::clone(&records);
        let forgotten_link = Arc::clone(&link);
        pass_during_save(
            &link,
            move || super::set_retention(&forgetting, &forgotten_link, false),
            move || {
                HelperEvents {
                    records: saving,
                    link: saved_link,
                }
                .resume("live", saved("vim"), 0);
            },
        );
        let messages = queued(&outbox);
        for id in ["kept", "live"] {
            assert!(
                resume_changes(&messages, id)
                    .iter()
                    .all(|change| !matches!(change, ResumeChange::Forget)),
                "{id}: retention off waits for the settings commit, {messages:?}"
            );
        }
        assert!(matches!(
            resume_changes(&messages, "live").first(),
            Some(ResumeChange::Saved(_))
        ));
        let pages = inventory(1, &records);
        let HelperMessage::Inventory { sessions, .. } = &pages[0] else {
            panic!("snapshot");
        };
        for id in ["kept", "live"] {
            let session = sessions.iter().find(|session| session.id == id).unwrap();
            assert!(
                matches!(
                    session.resume,
                    crate::terminal::ipc::InventoryResume::Saved { .. }
                ),
                "{id}"
            );
        }
    }
}
