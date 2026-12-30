use super::{
    begin_record, inventory, record_resize, record_title, store_pump, HelperEvents, HelperMessage,
    Link, SessionLife,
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
            sessions.iter().all(|session| session.id != "t") && !omitted.iter().any(|id| id == "t")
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
