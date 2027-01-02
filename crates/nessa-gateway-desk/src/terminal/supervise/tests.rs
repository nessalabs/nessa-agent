use super::mailbox::{Mailbox, OpenWait, RemoteTerminal};
use super::{
    control_error, start_error, ControlFailure, EnqueueHold, Gate, LiveSession, Phase,
    SupervisedEngine, Supervisor, DATA_QUEUE,
};
use crate::terminal::infrastructure::SystemHelper;
use crate::terminal::ipc::{self, HelperMessage, InventorySession};
use crate::terminal::{
    EngineCommand, EngineEvents, RunningTerminal, StartSpec, TerminalEngine, TerminalError,
    TerminalSignal, ViewKey,
};

#[cfg(test)]
mod input_queue {
    use super::{Mailbox, DATA_QUEUE};
    use crate::terminal::ipc::HelperMessage;

    fn input(bytes: &[u8]) -> HelperMessage {
        HelperMessage::Input {
            id: "t".into(),
            bytes: bytes.to_vec(),
        }
    }

    fn queued_bytes(mailbox: &Mailbox) -> Vec<Vec<u8>> {
        mailbox
            .lock()
            .data
            .iter()
            .filter_map(|message| match message {
                HelperMessage::Input { bytes, .. } => Some(bytes.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_full_data_queue_delivers_a_paste_in_order_or_rejects_it() {
        let mailbox = Mailbox::new();
        for _ in 0..DATA_QUEUE - 1 {
            assert!(mailbox.try_push(input(b"pad")));
        }
        let paste = vec![input(b"one"), input(b"two")];
        assert!(!mailbox.push_inputs(paste.clone(), false));
        let held = queued_bytes(&mailbox);
        assert_eq!(held.len(), DATA_QUEUE - 1);
        assert!(held.iter().all(|bytes| bytes == b"pad"));

        let mailbox = std::sync::Arc::new(mailbox);
        assert!(mailbox.try_push(input(b"pad")));
        let reading = std::sync::Arc::clone(&mailbox);
        let reader = std::thread::spawn(move || {
            let mut got = Vec::new();
            while got.len() < DATA_QUEUE + 2 {
                match reading.recv() {
                    Some(message) => got.push(message),
                    None => break,
                }
            }
            got
        });
        assert!(mailbox.push_inputs(paste, true));
        let got = reader.join().unwrap();
        let bytes = got
            .iter()
            .filter_map(|message| match message {
                HelperMessage::Input { bytes, .. } => Some(bytes.clone()),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert!(bytes
            .windows(2)
            .any(|pair| pair == [b"one".to_vec(), b"two".to_vec()]));
        assert!(!bytes
            .windows(2)
            .any(|pair| pair == [b"two".to_vec(), b"one".to_vec()]));
        mailbox.close();
        assert!(!mailbox.push_inputs(vec![input(b"one"), input(b"two")], true));
    }

    fn attach() -> HelperMessage {
        HelperMessage::Attach {
            id: "t".into(),
            connection: 1,
            view: "a".into(),
        }
    }

    fn resize() -> HelperMessage {
        HelperMessage::Resize {
            id: "t".into(),
            cols: 120,
            rows: 40,
        }
    }

    #[test]
    fn a_full_data_queue_delivers_attach_and_resize_or_rejects_them() {
        let mailbox = Mailbox::new();
        for _ in 0..DATA_QUEUE {
            assert!(mailbox.try_push(input(b"pad")));
        }
        assert!(!mailbox.push_inputs(vec![attach(), resize()], false));
        assert_eq!(queued_bytes(&mailbox).len(), DATA_QUEUE);
        assert!(mailbox
            .lock()
            .data
            .iter()
            .all(|message| matches!(message, HelperMessage::Input { .. })));

        let mailbox = std::sync::Arc::new(mailbox);
        let reading = std::sync::Arc::clone(&mailbox);
        let reader = std::thread::spawn(move || {
            let mut got = Vec::new();
            while got.len() < DATA_QUEUE + 2 {
                match reading.recv() {
                    Some(message) => got.push(message),
                    None => break,
                }
            }
            got
        });
        assert!(mailbox.push_inputs(vec![attach(), resize()], true));
        let got = reader.join().unwrap();
        let kinds = got
            .iter()
            .map(|message| match message {
                HelperMessage::Input { .. } => "input",
                HelperMessage::Attach { .. } => "attach",
                HelperMessage::Resize { .. } => "resize",
                _ => "other",
            })
            .collect::<Vec<_>>();
        assert!(kinds.windows(2).any(|pair| pair == ["attach", "resize"]));
        let attach_at = kinds.iter().position(|kind| *kind == "attach").unwrap();
        assert!(kinds[..attach_at].iter().all(|kind| *kind == "input"));
        mailbox.close();
        assert!(!mailbox.push_inputs(vec![attach(), resize()], true));
    }
}

#[cfg(test)]
mod delivery {
    use super::{
        EngineCommand, EngineEvents, HelperMessage, LiveSession, Mailbox, Phase, RemoteTerminal,
        RunningTerminal, SupervisedEngine, Supervisor, SystemHelper, TerminalEngine, TerminalError,
        TerminalSignal, ViewKey, DATA_QUEUE,
    };
    use crate::terminal::ProgramStatus;
    use nessa_timer::clock;
    use std::collections::{HashMap, HashSet};
    use std::path::PathBuf;
    use std::sync::atomic::AtomicU32;
    use std::sync::{Arc, Condvar, Mutex};
    use std::time::Duration;

    struct Idle;

    struct RelockingEvents(Arc<Supervisor>);

    impl EngineEvents for RelockingEvents {
        fn exited(&self, _: &str, _: Option<i32>, _: Option<ProgramStatus>) {}
        fn thread_ended(&self, _: &str) {}
        fn program_status(&self, _: &str, _: Option<ProgramStatus>) {}
        fn resume(&self, _: &str, _: crate::terminal::ResumeChange) {
            let _held = self.0.lock();
        }
    }

    impl EngineEvents for Idle {
        fn exited(&self, _: &str, _: Option<i32>, _: Option<ProgramStatus>) {}
        fn thread_ended(&self, _: &str) {}
        fn program_status(&self, _: &str, _: Option<ProgramStatus>) {}
    }

    fn ready_session() -> (Arc<SupervisedEngine>, Arc<Mailbox>) {
        let engine = SupervisedEngine::start_supervisor(
            PathBuf::from("/tmp/nessa-terminal-delivery"),
            PathBuf::from("/tmp/nessa-terminal-helper"),
            Arc::new(SystemHelper),
            false,
            Arc::new(AtomicU32::new(0)),
        );
        let mailbox = Arc::new(Mailbox::new());
        {
            let mut state = engine.supervisor.lock();
            state.phase = Phase::Ready;
            state.writer = Some(Arc::clone(&mailbox));
            state.sessions.insert(
                "t".into(),
                LiveSession {
                    events: Arc::new(Idle),
                    views: HashMap::new(),
                    redraw_pending: HashSet::new(),
                },
            );
        }
        (engine, mailbox)
    }

    #[test]
    fn a_retried_close_uses_one_token_and_confirms_only_on_its_link() {
        let (engine, mailbox) = ready_session();
        engine.retry_close("t");
        engine.retry_close("t");
        let HelperMessage::Close { id, token } = mailbox.recv().unwrap() else {
            panic!("expected close");
        };
        let outstanding = engine.supervisor.lock().closing.get(&id).map(Vec::len);
        assert_eq!(outstanding, Some(1));
        engine.supervisor.on_message(
            1,
            HelperMessage::Closed {
                id: id.clone(),
                token,
            },
        );
        assert!(engine.supervisor.lock().sessions.contains_key(&id));
        engine.supervisor.on_message(
            0,
            HelperMessage::Closed {
                id: id.clone(),
                token,
            },
        );
        assert!(!engine.supervisor.lock().sessions.contains_key(&id));
        assert!(!engine.supervisor.lock().closing.contains_key(&id));
    }

    #[test]
    fn a_retry_left_on_the_old_link_does_not_block_the_replacement() {
        let (engine, previous) = ready_session();
        engine.retry_close("t");
        let HelperMessage::Close { token: old, .. } = previous.recv().unwrap() else {
            panic!("expected close");
        };
        let replacement = Arc::new(Mailbox::new());
        {
            let mut state = engine.supervisor.lock();
            state.replace_link();
            state.writer = Some(replacement.clone());
        }
        engine.retry_close("t");
        let new = engine.supervisor.lock().closing.get("t").unwrap()[0].token;
        assert_ne!(old, new);
        engine.supervisor.on_message(
            0,
            HelperMessage::Closed {
                id: "t".into(),
                token: old,
            },
        );
        assert!(engine.supervisor.lock().sessions.contains_key("t"));
        engine.supervisor.on_message(
            1,
            HelperMessage::Closed {
                id: "t".into(),
                token: new,
            },
        );
        assert!(!engine.supervisor.lock().sessions.contains_key("t"));
    }

    #[test]
    fn a_detach_with_no_writer_drops_the_view() {
        let (engine, _mailbox) = ready_session();
        let key = ViewKey {
            connection: 7,
            view: "pane".into(),
        };
        let (out, _incoming) = crate::terminal::view_queue(1);
        {
            let mut state = engine.supervisor.lock();
            state.writer = None;
            state
                .sessions
                .get_mut("t")
                .unwrap()
                .views
                .insert(key.clone(), out);
            state
                .sessions
                .get_mut("t")
                .unwrap()
                .redraw_pending
                .insert(key.clone());
        }
        let remote = RemoteTerminal {
            id: "t".into(),
            supervisor: Arc::clone(&engine.supervisor),
        };
        let error = remote.send(EngineCommand::Detach { key: key.clone() });
        assert!(matches!(error, Err(TerminalError::Unavailable)));
        let state = engine.supervisor.lock();
        let session = state.sessions.get("t").unwrap();
        assert!(!session.views.contains_key(&key));
        assert!(!session.redraw_pending.contains(&key));
    }

    #[test]
    fn a_frame_is_applied_on_the_link_it_arrived_on() {
        let (engine, _mailbox) = ready_session();
        {
            let mut state = engine.supervisor.lock();
            state.link = 1;
        }
        {
            let mut state = engine.supervisor.lock();
            state.link = 2;
        }
        engine.apply_frame(1, HelperMessage::ThreadEnded { id: "t".into() });
        assert!(engine.supervisor.lock().sessions.contains_key("t"));
        engine.apply_frame(2, HelperMessage::ThreadEnded { id: "t".into() });
        assert!(!engine.supervisor.lock().sessions.contains_key("t"));
    }

    #[test]
    fn a_link_opened_after_shutdown_looked_is_closed_when_the_steward_ends() {
        struct IdleChild {
            entered: std::sync::mpsc::SyncSender<()>,
            gate: Arc<(Mutex<bool>, Condvar)>,
        }
        impl crate::terminal::HelperChild for IdleChild {
            fn id(&self) -> u32 {
                7
            }
            fn try_wait(&mut self) -> bool {
                false
            }
            fn kill(&mut self) {}
            fn wait(&mut self) {}
            fn attached(&mut self, _: u32) {
                let _ = self.entered.send(());
                let (lock, wake) = &*self.gate;
                let mut open = lock.lock().unwrap();
                while !*open {
                    open = wake.wait(open).unwrap();
                }
            }
        }
        struct GatedSpawner {
            entered: std::sync::mpsc::SyncSender<()>,
            gate: Arc<(Mutex<bool>, Condvar)>,
        }
        impl crate::terminal::HelperSpawner for GatedSpawner {
            fn spawn(
                &self,
                _spec: &crate::terminal::HelperSpawn,
            ) -> std::io::Result<Box<dyn crate::terminal::HelperChild>> {
                Ok(Box::new(IdleChild {
                    entered: self.entered.clone(),
                    gate: Arc::clone(&self.gate),
                }))
            }
        }

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("helper.sock");
        let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
        let gate = Arc::new((Mutex::new(false), Condvar::new()));
        let (entered, launching) = std::sync::mpsc::sync_channel(1);
        let engine = SupervisedEngine::start_supervisor(
            path,
            PathBuf::from("/tmp/nessa-terminal-helper"),
            Arc::new(GatedSpawner {
                entered,
                gate: Arc::clone(&gate),
            }),
            true,
            Arc::new(AtomicU32::new(0)),
        );
        engine.ensure_started();
        launching.recv_timeout(Duration::from_secs(5)).unwrap();
        let supervisor = Arc::clone(&engine.supervisor);
        let leaving = std::thread::spawn(move || drop(engine));
        let deadline = clock::os::now() + Duration::from_secs(5);
        while supervisor.lock().phase != Phase::Stopping && clock::os::now() < deadline {
            clock::os::sleep(Duration::from_millis(5));
        }
        assert_eq!(supervisor.lock().phase, Phase::Stopping);
        *gate.0.lock().unwrap() = true;
        gate.1.notify_all();

        let (mut stream, _) = listener.accept().unwrap();
        if stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .is_err()
        {
            stream.set_nonblocking(true).unwrap();
        }
        let mut rest = Vec::new();
        let read = std::io::Read::read_to_end(&mut stream, &mut rest);
        assert!(
            read.is_ok(),
            "the link stayed open after the steward ended: {read:?}"
        );
        leaving.join().unwrap();
        assert_eq!(supervisor.lock().phase, Phase::Stopped);
    }

    #[test]
    fn a_replacement_socket_ignores_the_previous_socket() {
        struct IdleChild;
        impl crate::terminal::HelperChild for IdleChild {
            fn id(&self) -> u32 {
                7
            }
            fn try_wait(&mut self) -> bool {
                false
            }
            fn kill(&mut self) {}
            fn wait(&mut self) {}
        }

        let path = std::env::temp_dir().join(format!("nessa-link-{}.sock", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
        listener.set_nonblocking(true).unwrap();
        let release = Arc::new((Mutex::new(false), Condvar::new()));
        let waiting = Arc::clone(&release);
        let accepted = std::thread::spawn(move || {
            let stream = loop {
                match listener.accept() {
                    Ok((stream, _)) => break Some(stream),
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        if *waiting.0.lock().unwrap() {
                            break None;
                        }
                        clock::os::sleep(Duration::from_millis(10));
                    }
                    Err(error) => panic!("accept failed: {error}"),
                }
            };
            let Some(stream) = stream else {
                return;
            };
            let (lock, wake) = &*waiting;
            let mut go = lock.lock().unwrap();
            while !*go {
                go = wake.wait(go).unwrap();
            }
            drop(stream);
        });
        struct StopListening(Arc<(Mutex<bool>, Condvar)>);
        impl Drop for StopListening {
            fn drop(&mut self) {
                *self.0 .0.lock().unwrap() = true;
                self.0 .1.notify_all();
            }
        }
        let _stop = StopListening(Arc::clone(&release));

        let engine = SupervisedEngine::start_supervisor(
            path.clone(),
            PathBuf::from("/tmp/nessa-terminal-helper"),
            Arc::new(SystemHelper),
            true,
            Arc::new(AtomicU32::new(0)),
        );
        let (out, mut incoming) = crate::terminal::view_queue(1);
        let key = ViewKey {
            connection: 7,
            view: "pane".into(),
        };
        {
            let mut state = engine.supervisor.lock();
            state.generation = 1;
            state.link = 1;
            state.link_dead = true;
            state.phase = Phase::Ready;
            state.sessions.insert(
                "t".into(),
                LiveSession {
                    events: Arc::new(Idle),
                    views: HashMap::from([(key, out)]),
                    redraw_pending: HashSet::new(),
                },
            );
        }
        let child: Arc<Mutex<Box<dyn crate::terminal::HelperChild>>> =
            Arc::new(Mutex::new(Box::new(IdleChild)));
        engine.supervisor.reconnect(child).unwrap();
        engine.supervisor.mark_dead(1);
        {
            let state = engine.supervisor.lock();
            assert!(!state.link_dead);
            assert_eq!(state.link, 2);
        }
        engine
            .supervisor
            .on_message(1, HelperMessage::ThreadEnded { id: "t".into() });
        assert!(engine.supervisor.lock().sessions.contains_key("t"));
        assert!(!engine.supervisor.accept_frame(
            1,
            &crate::terminal::ipc::Envelope {
                generation: 4,
                message: HelperMessage::Ready,
            },
        ));
        engine.supervisor.deliver_output(
            1,
            "t".into(),
            7,
            "pane".into(),
            vec![serde_json::json!({"seq": 1})],
        );
        assert!(incoming.try_recv().is_none());
        engine.supervisor.deliver_output(
            2,
            "t".into(),
            7,
            "pane".into(),
            vec![serde_json::json!({"seq": 2})],
        );
        match incoming.try_recv() {
            Some(TerminalSignal::Output { message, .. }) => assert!(message.contains('2')),
            other => panic!("replacement socket did not deliver: {other:?}"),
        }
        let _ = std::fs::remove_file(&path);
        {
            let (lock, wake) = &*release;
            *lock.lock().unwrap() = true;
            wake.notify_all();
        }
        accepted.join().unwrap();
        let writer = engine.supervisor.lock().writer.take();
        if let Some(writer) = writer {
            writer.close();
        }
    }

    fn pad() -> HelperMessage {
        HelperMessage::Input {
            id: "t".into(),
            bytes: b"pad".to_vec(),
        }
    }

    #[test]
    fn an_attach_whose_initial_output_arrives_before_the_caller_continues_still_reaches_the_view() {
        let (engine, mailbox) = ready_session();
        for _ in 0..DATA_QUEUE {
            assert!(mailbox.try_push(pad()));
        }
        let (out, mut incoming) = crate::terminal::view_queue(4);
        let key = ViewKey {
            connection: 7,
            view: "pane".into(),
        };
        let watching = Arc::clone(&engine.supervisor);
        let freeing = Arc::clone(&mailbox);
        let waiter = std::thread::spawn(move || {
            let deadline = clock::os::now() + Duration::from_secs(2);
            loop {
                let registered = watching.lock().sessions.get("t").is_some_and(|session| {
                    session.views.contains_key(&ViewKey {
                        connection: 7,
                        view: "pane".into(),
                    })
                });
                if registered {
                    break;
                }
                assert!(
                    clock::os::now() < deadline,
                    "destination was not registered"
                );
                std::thread::yield_now();
            }
            watching.deliver_output(
                0,
                "t".into(),
                7,
                "pane".into(),
                vec![serde_json::json!({"seq": 1})],
            );
            assert!(freeing.recv().is_some());
        });
        let remote = RemoteTerminal {
            id: "t".into(),
            supervisor: Arc::clone(&engine.supervisor),
        };
        remote
            .send(EngineCommand::Attach {
                key: key.clone(),
                out,
            })
            .unwrap();
        waiter.join().unwrap();
        match incoming.try_recv() {
            Some(TerminalSignal::Output {
                view_id, message, ..
            }) => {
                assert_eq!(view_id, "pane");
                assert!(message.contains("seq"));
            }
            other => panic!("initial frame was dropped: {other:?}"),
        }
        assert!(engine
            .supervisor
            .lock()
            .sessions
            .get("t")
            .unwrap()
            .views
            .contains_key(&key));
    }

    #[test]
    fn a_rejected_attach_enqueue_does_not_leave_that_view_registered() {
        let (engine, mailbox) = ready_session();
        mailbox.close();
        let (out, _incoming) = crate::terminal::view_queue(1);
        let key = ViewKey {
            connection: 7,
            view: "pane".into(),
        };
        let remote = RemoteTerminal {
            id: "t".into(),
            supervisor: Arc::clone(&engine.supervisor),
        };
        assert!(matches!(
            remote.send(EngineCommand::Attach {
                key: key.clone(),
                out
            }),
            Err(TerminalError::Unavailable)
        ));
        assert!(!engine
            .supervisor
            .lock()
            .sessions
            .get("t")
            .unwrap()
            .views
            .contains_key(&key));
    }

    #[test]
    fn a_window_with_no_room_still_hears_that_the_helper_ended() {
        let (engine, _mailbox) = ready_session();
        let (out, mut incoming) = crate::terminal::view_queue(1);
        out.try_send(TerminalSignal::Listed).unwrap();
        let sessions = {
            let mut state = engine.supervisor.lock();
            let key = ViewKey {
                connection: 7,
                view: "pane".into(),
            };
            state.sessions.get_mut("t").unwrap().views.insert(key, out);
            std::mem::take(&mut state.sessions)
        };
        engine
            .supervisor
            .finish_sessions(sessions, std::collections::HashMap::new());
        assert_eq!(incoming.try_recv(), Some(TerminalSignal::Listed));
        for message in crate::terminal::ended_messages() {
            assert_eq!(
                incoming.try_recv(),
                Some(TerminalSignal::Output {
                    terminal_id: "t".into(),
                    view_id: "pane".into(),
                    message,
                })
            );
        }
        assert_eq!(incoming.try_recv(), None);
    }

    #[test]
    fn a_saturated_redraw_is_not_lost_when_the_data_queue_is_full() {
        let (engine, mailbox) = ready_session();
        let (out, _incoming) = crate::terminal::view_queue(1);
        assert!(out.try_send(TerminalSignal::Listed).is_ok());
        let key = ViewKey {
            connection: 7,
            view: "pane".into(),
        };
        engine
            .supervisor
            .lock()
            .sessions
            .get_mut("t")
            .unwrap()
            .views
            .insert(key, out);
        for _ in 0..DATA_QUEUE {
            assert!(mailbox.try_push(pad()));
        }
        engine.supervisor.deliver_output(
            0,
            "t".into(),
            7,
            "pane".into(),
            vec![serde_json::json!({"seq": 2})],
        );
        assert!(mailbox.lock().control.iter().any(|message| matches!(
            message,
            HelperMessage::Saturated { view, .. } if view == "pane"
        )));
        assert!(mailbox
            .lock()
            .data
            .iter()
            .all(|message| matches!(message, HelperMessage::Input { .. })));
        assert!(engine
            .supervisor
            .lock()
            .sessions
            .get("t")
            .unwrap()
            .redraw_pending
            .is_empty());
    }

    fn hold_steward(engine: &SupervisedEngine) {
        let supervisor = Arc::clone(&engine.supervisor);
        let thread = std::thread::Builder::new()
            .name("terminal-helper-test".into())
            .spawn(move || {
                let mut state = supervisor.lock();
                while !matches!(state.phase, Phase::Stopping | Phase::Stopped) {
                    state = supervisor
                        .changed
                        .wait(state)
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                }
                state.phase = Phase::Stopped;
                supervisor.changed.notify_all();
            })
            .unwrap();
        *engine
            .steward
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(thread);
    }

    fn cached_session() -> super::InventorySession {
        super::InventorySession {
            id: "t".into(),
            spec: super::StartSpec {
                folder: PathBuf::from("/tmp"),
                shell: PathBuf::from("/bin/sh"),
                kind: crate::terminal::TerminalKind::Shell,
                size: crate::terminal::GridSize { cols: 80, rows: 24 },
                resume_token: None,
                resume: None,
                identity: None,
            },
            life: super::ipc::SessionLife::Running,
            program_status: None,
        }
    }

    #[test]
    fn bind_does_not_register_a_session_a_completed_inventory_dropped() {
        let engine = SupervisedEngine::start_supervisor(
            PathBuf::from("/tmp/nessa-terminal-delivery"),
            PathBuf::from("/tmp/nessa-terminal-helper"),
            Arc::new(SystemHelper),
            false,
            Arc::new(AtomicU32::new(0)),
        );
        hold_steward(&engine);
        {
            let mut state = engine.supervisor.lock();
            state.phase = Phase::Ready;
            state.inventory_complete = true;
            state.inventory = vec![cached_session()];
            state.omitted = vec!["t".into()];
        }
        assert!(engine.bind("t", Arc::new(Idle)).is_ok());
        engine
            .supervisor
            .on_message(0, HelperMessage::ThreadEnded { id: "t".into() });
        let state = engine.supervisor.lock();
        assert!(state.inventory.is_empty());
        assert!(state.omitted.is_empty());
        assert!(!state.sessions.contains_key("t"));
        drop(state);
        assert!(matches!(
            engine.bind("t", Arc::new(Idle)),
            Err(TerminalError::NotFound)
        ));
        assert!(!engine.supervisor.lock().sessions.contains_key("t"));
        assert!(engine
            .inventory()
            .is_some_and(|sessions| sessions.is_empty()));
    }

    #[test]
    fn a_rename_acknowledgement_completes_only_the_request_it_names() {
        let (engine, mailbox) = ready_session();
        let first = Arc::clone(&engine);
        let first_call = std::thread::spawn(move || first.rename_session("t", "logs"));
        let HelperMessage::Rename {
            token: first_token,
            title,
            ..
        } = mailbox.recv().expect("first rename")
        else {
            panic!("first rename was not queued");
        };
        assert_eq!(title, "logs");
        let second = Arc::clone(&engine);
        let second_call = std::thread::spawn(move || second.rename_session("t", "build"));
        let HelperMessage::Rename {
            token: second_token,
            title,
            ..
        } = mailbox.recv().expect("second rename")
        else {
            panic!("second rename was not queued");
        };
        assert_eq!(title, "build");
        assert_ne!(first_token, second_token);
        engine.supervisor.on_message(
            0,
            HelperMessage::Renamed {
                id: "t".into(),
                token: first_token,
                title: "logs".into(),
            },
        );
        let recorded = first_call.join().unwrap().unwrap().unwrap();
        assert_eq!(recorded.token, first_token);
        assert_eq!(recorded.title, "logs");
        let waiting = engine
            .supervisor
            .lock()
            .renaming
            .get("t")
            .map(|pending| pending.iter().map(|held| held.token).collect::<Vec<_>>())
            .unwrap_or_default();
        assert_eq!(waiting, vec![second_token]);
        engine.supervisor.on_message(
            0,
            HelperMessage::Renamed {
                id: "t".into(),
                token: 0,
                title: "other".into(),
            },
        );
        assert_eq!(
            engine
                .supervisor
                .lock()
                .renaming
                .get("t")
                .map(|pending| pending.len()),
            Some(1)
        );
        engine.supervisor.on_message(
            0,
            HelperMessage::Renamed {
                id: "t".into(),
                token: second_token,
                title: "build".into(),
            },
        );
        let recorded = second_call.join().unwrap().unwrap().unwrap();
        assert_eq!(recorded.token, second_token);
        assert_eq!(recorded.title, "build");
        assert!(first_token < second_token);
        assert!(engine.supervisor.lock().renaming.is_empty());
    }

    #[test]
    fn a_second_rename_does_not_take_a_token_before_the_first_is_queued() {
        let (engine, mailbox) = ready_session();
        let entered = Arc::new(super::Gate {
            flag: Mutex::new(false),
            wake: Condvar::new(),
        });
        let release = Arc::new(super::Gate {
            flag: Mutex::new(false),
            wake: Condvar::new(),
        });
        let second_gate = Arc::new(super::Gate {
            flag: Mutex::new(false),
            wake: Condvar::new(),
        });
        {
            let supervisor = &engine.supervisor;
            *supervisor.enqueue_hold.lock().unwrap() = Some(super::EnqueueHold {
                entered: Arc::clone(&entered),
                release: Arc::clone(&release),
            });
            *supervisor.second_gate.lock().unwrap() = Some(Arc::clone(&second_gate));
        }
        let first = Arc::clone(&engine);
        let first_call = std::thread::spawn(move || first.rename_session("t", "logs"));
        {
            let mut seen = entered.flag.lock().unwrap();
            let deadline = clock::os::now() + Duration::from_secs(2);
            while !*seen {
                let now = clock::os::now();
                assert!(now < deadline, "first rename did not reach the enqueue");
                let (guard, timeout) = entered
                    .wake
                    .wait_timeout(seen, deadline - now)
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                seen = guard;
                if timeout.timed_out() && !*seen {
                    panic!("first rename did not reach the enqueue");
                }
            }
        }
        let second = Arc::clone(&engine);
        let second_call = std::thread::spawn(move || second.rename_session("t", "build"));
        let deadline = clock::os::now() + Duration::from_secs(2);
        while engine
            .supervisor
            .entrants
            .load(std::sync::atomic::Ordering::Relaxed)
            < 2
        {
            assert!(clock::os::now() < deadline, "second rename did not enter");
            std::thread::yield_now();
        }
        assert_eq!(
            engine
                .supervisor
                .next_control
                .load(std::sync::atomic::Ordering::Relaxed),
            2
        );
        assert!(mailbox.lock().control.is_empty());
        {
            *second_gate.flag.lock().unwrap() = true;
            second_gate.wake.notify_all();
        }
        let deadline = clock::os::now() + Duration::from_secs(2);
        while engine
            .supervisor
            .reached_lock
            .load(std::sync::atomic::Ordering::Relaxed)
            < 2
        {
            assert!(
                clock::os::now() < deadline,
                "second rename did not reach the lock"
            );
            std::thread::yield_now();
        }
        assert_eq!(
            engine
                .supervisor
                .next_control
                .load(std::sync::atomic::Ordering::Relaxed),
            2
        );
        {
            *release.flag.lock().unwrap() = true;
            release.wake.notify_all();
        }
        let HelperMessage::Rename {
            token: first_token,
            title,
            ..
        } = mailbox.recv().expect("first rename")
        else {
            panic!("first rename was not queued");
        };
        assert_eq!(title, "logs");
        let HelperMessage::Rename {
            token: second_token,
            title,
            ..
        } = mailbox.recv().expect("second rename")
        else {
            panic!("second rename was not queued");
        };
        assert_eq!(title, "build");
        assert!(first_token < second_token);
        engine.supervisor.on_message(
            0,
            HelperMessage::Renamed {
                id: "t".into(),
                token: first_token,
                title: "logs".into(),
            },
        );
        engine.supervisor.on_message(
            0,
            HelperMessage::Renamed {
                id: "t".into(),
                token: second_token,
                title: "build".into(),
            },
        );
        assert!(first_call.join().unwrap().is_ok());
        assert!(second_call.join().unwrap().is_ok());
    }

    #[test]
    fn a_close_acknowledgement_completes_only_the_request_it_names() {
        let (engine, mailbox) = ready_session();
        let first = Arc::clone(&engine);
        let first_call = std::thread::spawn(move || first.close_session("t"));
        let HelperMessage::Close {
            token: first_token, ..
        } = mailbox.recv().expect("first close")
        else {
            panic!("first close was not queued");
        };
        let second = Arc::clone(&engine);
        let second_call = std::thread::spawn(move || second.close_session("t"));
        let HelperMessage::Close {
            token: second_token,
            ..
        } = mailbox.recv().expect("second close")
        else {
            panic!("second close was not queued");
        };
        assert_ne!(first_token, second_token);
        engine.supervisor.on_message(
            0,
            HelperMessage::Closed {
                id: "t".into(),
                token: first_token,
            },
        );
        assert!(matches!(
            first_call.join().unwrap().unwrap(),
            crate::terminal::SessionClose::Confirmed
        ));
        assert_eq!(
            engine
                .supervisor
                .lock()
                .closing
                .get("t")
                .map(|pending| pending.len()),
            Some(1)
        );
        engine.supervisor.on_message(
            0,
            HelperMessage::Closed {
                id: "t".into(),
                token: second_token,
            },
        );
        assert!(matches!(
            second_call.join().unwrap().unwrap(),
            crate::terminal::SessionClose::Confirmed
        ));
        assert!(engine.supervisor.lock().closing.is_empty());
    }

    #[test]
    fn an_exit_after_inventory_is_applied_in_order() {
        let (engine, _mailbox) = ready_session();
        let order = Arc::new(Mutex::new(Vec::new()));
        let recorded = Arc::clone(&order);
        engine.on_frames(Arc::new(move |_epoch, message| {
            let name = match &message {
                HelperMessage::Inventory { .. } => "inventory",
                HelperMessage::Exited { .. } => "exited",
                _ => "other",
            };
            recorded.lock().unwrap().push(name);
        }));
        let link = engine.supervisor.lock().link;
        engine.supervisor.deliver(
            link,
            HelperMessage::Inventory {
                sessions: Vec::new(),
                omitted: Vec::new(),
                page: 0,
                done: true,
            },
        );
        engine.supervisor.deliver(
            link,
            HelperMessage::Exited {
                id: "missing".into(),
                status: Some(0),
                program_status: None,
            },
        );
        assert_eq!(order.lock().unwrap().as_slice(), ["inventory", "exited"]);
    }

    #[test]
    fn a_resume_report_does_not_hold_the_supervisor_lock() {
        let (engine, _mailbox) = ready_session();
        engine
            .supervisor
            .lock()
            .sessions
            .get_mut("t")
            .unwrap()
            .events = Arc::new(RelockingEvents(Arc::clone(&engine.supervisor)));
        let reporting = Arc::clone(&engine);
        let call = std::thread::spawn(move || {
            reporting.supervisor.on_message(
                0,
                HelperMessage::Resume {
                    id: "t".into(),
                    change: crate::terminal::ResumeChange::Forget,
                },
            );
        });
        let deadline = clock::os::now() + Duration::from_secs(2);
        while !call.is_finished() {
            assert!(
                clock::os::now() < deadline,
                "resume report held the supervisor lock"
            );
            std::thread::yield_now();
        }
        call.join().unwrap();
    }

    #[test]
    fn a_start_that_was_asked_says_nothing_happened_only_when_the_helper_does() {
        for (failure, error) in [
            (
                super::ControlFailure::Failed("no such shell".into()),
                TerminalError::Spawn("no such shell".into()),
            ),
            (
                super::ControlFailure::TimedOut,
                TerminalError::StartUnsure("no answer in time".into()),
            ),
            (
                super::ControlFailure::BrokeAfterStart("no screen".into()),
                TerminalError::StartUnsure("no screen".into()),
            ),
            (super::ControlFailure::Stopped, TerminalError::Unknown),
        ] {
            assert_eq!(super::start_error(failure), error);
        }
    }

    #[test]
    fn a_control_acknowledgement_that_does_not_arrive_is_unknown() {
        let pending = super::OpenWait::new();
        let failure = pending
            .wait(Duration::from_millis(20))
            .expect_err("the acknowledgement does not arrive");
        assert!(matches!(failure, super::ControlFailure::TimedOut));
        assert_eq!(super::control_error(failure), TerminalError::Unknown);
        assert_eq!(
            super::control_error(super::ControlFailure::Failed("rejected".into())),
            TerminalError::Refused
        );
    }
}
