use super::batch::BatchSlot;
use super::engine::{GhosttyEngine, PumpCommand, SessionPump};
use super::helper_socket::{bind, same_user};
use super::ipc::{self, HelperMessage, InventorySession, SessionLife};
use super::{
    EngineEvents, Processes, ProgramStatus, ResumeChange, StartSpec, SystemProcesses, ViewKey,
};
use pty_runtime::Runtime;
use std::collections::{HashMap, VecDeque};
use std::io::{BufReader, Read};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, Weak};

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
    closing: Vec<(Weak<Outbox>, u64)>,
}

struct Link {
    slot: Mutex<LinkSlot>,
    #[cfg(test)]
    before_send: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
}

struct LinkSlot {
    outbox: Option<Arc<Outbox>>,
    next_clear: u64,
    clears: HashMap<String, PendingClear>,
}

struct PendingClear {
    token: u64,
    save: Option<ResumeChange>,
}

impl Link {
    fn new() -> Self {
        Self {
            slot: Mutex::new(LinkSlot {
                outbox: None,
                next_clear: 0,
                clears: HashMap::new(),
            }),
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
        for (id, clear) in &slot.clears {
            outbox.push(Item::Control(HelperMessage::ResumeClear {
                id: id.clone(),
                token: clear.token,
            }));
        }
        for page in pages {
            outbox.push(Item::Control(page));
        }
        slot.outbox = Some(outbox);
    }

    fn resume(&self, id: &str, change: ResumeChange) {
        let mut slot = self.slot.lock().unwrap_or_else(|error| error.into_inner());
        let message = match change {
            ResumeChange::Forget => {
                slot.next_clear += 1;
                let token = slot.next_clear;
                slot.clears
                    .insert(id.to_owned(), PendingClear { token, save: None });
                HelperMessage::ResumeClear {
                    id: id.to_owned(),
                    token,
                }
            }
            change => match slot.clears.get_mut(id) {
                Some(clear) => {
                    clear.save = Some(change);
                    HelperMessage::ResumeClear {
                        id: id.to_owned(),
                        token: clear.token,
                    }
                }
                None => HelperMessage::Resume {
                    id: id.to_owned(),
                    change,
                },
            },
        };
        if let Some(outbox) = &slot.outbox {
            outbox.push(Item::Control(message));
        }
    }

    fn cleared(&self, id: String, token: u64) {
        let mut slot = self.slot.lock().unwrap_or_else(|error| error.into_inner());
        if slot
            .clears
            .get(&id)
            .is_none_or(|clear| clear.token != token)
        {
            return;
        }
        let clear = slot.clears.remove(&id).expect("clear token matched");
        if let (Some(change), Some(outbox)) = (clear.save, &slot.outbox) {
            outbox.push(Item::Control(HelperMessage::Resume { id, change }));
        }
    }

    fn forget_staged_save(&self, id: &str) {
        let mut slot = self.slot.lock().unwrap_or_else(|error| error.into_inner());
        if let Some(clear) = slot.clears.get_mut(id) {
            clear.save = None;
        }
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

    fn resume(&self, terminal: &str, change: ResumeChange) {
        let records = pumps(&self.records);
        if records.contains_key(terminal) {
            self.link.resume(terminal, change);
        }
    }

    fn thread_ended(&self, terminal: &str) {
        let mut records = pumps(&self.records);
        let record = records.remove(terminal);
        self.link.forget_staged_save(terminal);
        if let Some(record) = record {
            for (outbox, token) in record.closing {
                if let Some(outbox) = outbox.upgrade() {
                    push_closed(&outbox, terminal.to_owned(), token);
                }
            }
        }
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
    let link = Arc::new(Link::new());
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
        HelperMessage::ResumeCleared { id, token } => link.cleared(id, token),
        HelperMessage::Open { id, spec } => {
            let spec = *spec;
            if !begin_record(sessions, &id, spec.clone()) {
                outbox.push(Item::Control(HelperMessage::OpenFailed {
                    id,
                    reason: "already open".into(),
                    may_have_run: false,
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
                        may_have_run: matches!(error, super::TerminalError::StartUnsure(_)),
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
            close_record(sessions, outbox, id, token);
        }
        _ => {}
    }
}

fn push_closed(outbox: &Outbox, id: String, token: u64) {
    outbox.push(Item::Control(HelperMessage::Closed { id, token }));
}

fn close_record(
    sessions: &Mutex<HashMap<String, Record>>,
    outbox: &Arc<Outbox>,
    id: String,
    token: u64,
) {
    let pump = {
        let mut records = pumps(sessions);
        let Some(record) = records.get_mut(&id) else {
            push_closed(outbox, id, token);
            return;
        };
        record
            .closing
            .retain(|(waiting, _)| waiting.strong_count() > 0);
        record.closing.push((Arc::downgrade(outbox), token));
        record.pump.take()
    };
    if let Some(pump) = pump {
        pump.send(PumpCommand::Close);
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
            closing: Vec::new(),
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
        begin_record, inventory, record_resize, record_title, store_pump, HelperEvents,
        HelperMessage, Link, SessionLife,
    };
    use crate::terminal::{AcceptedRecord, EngineEvents, GridSize, ResumeChange, TerminalKind};
    use std::collections::HashMap;
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};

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
        let link = Arc::new(Link::new());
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
    fn a_close_stays_in_inventory_until_the_pump_ends() {
        let records = Arc::new(Mutex::new(HashMap::new()));
        assert!(begin_record(&records, "t", spec(None)));
        store_pump(&records, "t", super::SessionPump::open());
        let outbox = || {
            Arc::new(super::Outbox {
                items: Mutex::new(std::collections::VecDeque::new()),
                wake: std::sync::Condvar::new(),
            })
        };
        let original = outbox();
        let replacement = outbox();
        super::close_record(&records, &original, "t".into(), 1);
        assert!(original.try_pop().is_none());
        let pages = inventory(1, &records);
        assert!(
            matches!(&pages[0], HelperMessage::Inventory { sessions, .. } if
            sessions.iter().any(|session| session.id == "t"))
        );
        let link = Arc::new(Link::new());
        link.publish(&records, 1, replacement.clone());
        while replacement.try_pop().is_some() {}
        HelperEvents {
            records: records.clone(),
            link,
        }
        .thread_ended("t");
        assert!(matches!(original.try_pop(), Some(super::Item::Control(
            HelperMessage::Closed { id, token: 1 })) if id == "t"));
        assert!(matches!(replacement.try_pop(), Some(super::Item::Control(
            HelperMessage::ThreadEnded { id })) if id == "t"));
        assert!(replacement.try_pop().is_none());
        assert!(!records.lock().unwrap().contains_key("t"));
    }

    #[test]
    fn a_pump_that_ends_is_absent_from_the_next_inventory() {
        let records = Arc::new(Mutex::new(HashMap::new()));
        let link = Arc::new(Link::new());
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
        let link = Arc::new(Link::new());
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

    #[test]
    fn a_clear_replays_before_inventory_and_holds_later_saves_for_its_ack() {
        let records = Arc::new(Mutex::new(HashMap::new()));
        let link = Arc::new(Link::new());
        let events = HelperEvents {
            records: Arc::clone(&records),
            link: Arc::clone(&link),
        };
        let connect = || {
            let outbox = Arc::new(super::Outbox {
                items: Mutex::new(std::collections::VecDeque::new()),
                wake: std::sync::Condvar::new(),
            });
            link.publish(&records, 1, Arc::clone(&outbox));
            outbox
        };
        let next = |outbox: &super::Outbox| match outbox.try_pop() {
            Some(super::Item::Control(message)) => Some(message),
            None => None,
            _ => panic!("expected control frame"),
        };
        let save = ResumeChange::Saved(AcceptedRecord {
            pid: 7,
            started: None,
            uid: 1,
            argv: vec!["nvim".into()],
            cwd: None,
            owner_cwd: None,
            time: 1,
        });
        assert!(begin_record(&records, "t", spec(None)));
        let first = connect();
        assert_eq!(next(&first), Some(HelperMessage::Ready));
        assert!(matches!(
            next(&first),
            Some(HelperMessage::Inventory { .. })
        ));
        events.resume("t", ResumeChange::Forget);
        let Some(HelperMessage::ResumeClear {
            token: first_token, ..
        }) = next(&first)
        else {
            panic!("expected clear before transport failure");
        };
        events.resume("t", save.clone());
        assert_eq!(
            next(&first),
            Some(HelperMessage::ResumeClear {
                id: "t".into(),
                token: first_token,
            })
        );
        assert_eq!(next(&first), None);
        link.clear();
        events.resume("t", save.clone());
        events.resume("t", ResumeChange::Forget);
        events.resume("t", save.clone());

        let replacement = connect();
        assert_eq!(next(&replacement), Some(HelperMessage::Ready));
        let Some(HelperMessage::ResumeClear { id, token }) = next(&replacement) else {
            panic!("replayed clear must precede inventory");
        };
        assert_eq!(id, "t");
        assert_ne!(token, first_token);
        assert!(matches!(
            next(&replacement),
            Some(HelperMessage::Inventory { .. })
        ));
        link.cleared(id.clone(), first_token);
        assert_eq!(next(&replacement), None);
        link.cleared(id.clone(), token);
        link.cleared(id.clone(), token);
        assert_eq!(
            next(&replacement),
            Some(HelperMessage::Resume {
                id: id.clone(),
                change: save.clone()
            })
        );
        assert_eq!(next(&replacement), None);

        link.clear();
        events.resume("t", ResumeChange::Forget);
        events.resume("t", save);
        events.thread_ended("t");
        let replacement = connect();
        assert_eq!(next(&replacement), Some(HelperMessage::Ready));
        let Some(HelperMessage::ResumeClear { id, token }) = next(&replacement) else {
            panic!("a retired pump still owes its clear");
        };
        assert!(matches!(
            next(&replacement),
            Some(HelperMessage::Inventory { sessions, .. }) if sessions.is_empty()
        ));
        link.cleared(id, token);
        assert_eq!(next(&replacement), None);
    }

    #[test]
    fn a_reported_command_is_forwarded_and_not_stored() {
        let records = Arc::new(Mutex::new(HashMap::new()));
        let link = Arc::new(Link::new());
        let outbox = {
            let outbox = Arc::new(super::Outbox {
                items: Mutex::new(std::collections::VecDeque::new()),
                wake: std::sync::Condvar::new(),
            });
            link.publish(&records, 1, Arc::clone(&outbox));
            outbox
        };
        assert!(begin_record(&records, "t", spec(None)));
        HelperEvents {
            records: Arc::clone(&records),
            link,
        }
        .resume(
            "t",
            ResumeChange::Saved(AcceptedRecord {
                pid: 7,
                started: None,
                uid: 1,
                argv: vec!["nvim".into()],
                cwd: None,
                owner_cwd: None,
                time: 1,
            }),
        );
        let mut forwarded = false;
        while let Some(item) = outbox.try_pop() {
            let super::Item::Control(message) = item else {
                continue;
            };
            if let HelperMessage::Resume { id, change } = message {
                assert_eq!(id, "t");
                assert!(matches!(change, ResumeChange::Saved(_)));
                forwarded = true;
            }
        }
        assert!(forwarded);
        let pages = inventory(1, &records);
        let HelperMessage::Inventory { sessions, .. } = &pages[0] else {
            panic!("snapshot");
        };
        assert_eq!(sessions[0].id, "t");
    }
}
