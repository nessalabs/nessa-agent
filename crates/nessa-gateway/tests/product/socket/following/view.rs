use super::*;
use crate::product::chat_access::tests::session_follows;
use crate::product::read_access::admit_conversation;
use async_trait::async_trait;
use nessa_gateway_follows::contract_tests::{whole_contract, SourceHarness};
use nessa_gateway_follows::{Followed, NotRead};
use nessa_gateway_sessions::{ChatView, Viewer};
use std::sync::atomic::AtomicUsize;

struct Chat {
    fixture: SubscriptionFixture,
    names: AtomicUsize,
}

#[async_trait]
impl SourceHarness for Chat {
    type Source = ChatView;

    async fn follow(&self) -> ChatView {
        session_follows(&self.fixture.state, None).view(self.fixture.id.clone(), None)
    }

    fn caller(&self) -> Viewer {
        Viewer {
            session: self.fixture.session.clone(),
            proof: None,
        }
    }

    async fn change(&self) -> String {
        let name = format!("Name {}", self.names.fetch_add(1, Ordering::SeqCst));
        let params = json!({
            "sessionId": self.fixture.id.to_string(),
            "requestId": name,
            "title": name,
        });
        let renamed = self.fixture.call("sessions.rename", params).await;
        assert_eq!(renamed["payload"]["applied"], true, "{renamed}");
        name
    }
}

#[tokio::test]
async fn spec_follow_033_a_chats_view_keeps_what_every_source_promises() {
    let fixture = SubscriptionFixture::new().await;
    fixture.turn("turn-1").await;
    fixture.settled_read(1).await;
    whole_contract(&Chat {
        fixture,
        names: AtomicUsize::new(0),
    })
    .await;
}

#[tokio::test]
async fn a_view_is_told_whole_and_then_only_when_it_changes() {
    let fixture = SubscriptionFixture::new().await;
    let mut client = fixture.connect();
    let id = client.follow_view("view", &fixture.id).await;
    let first = client.next().await;
    assert_eq!(first["event"], "follows.changed");
    assert_eq!(first["payload"]["followId"], id);
    assert_eq!(first["payload"]["whole"], true);
    assert_eq!(view(&first)["sessionId"], fixture.id.to_string());
    assert!(first["payload"]["change"]["cursor"]["incarnation"].is_string());
    let read = fixture
        .call("sessions.get", json!({"sessionId": fixture.id.to_string()}))
        .await;
    assert_eq!(read["payload"]["messages"], view(&first)["messages"]);
    client.nothing_told(&id).await;
    client.close().await;
}

#[tokio::test]
async fn a_view_carries_the_gateways_time_from_its_clock() {
    struct ViewClock(AtomicU64);
    impl Clock for ViewClock {
        fn unix_milliseconds(&self) -> u64 {
            self.0.load(Ordering::SeqCst)
        }
    }
    let mut fixture = SubscriptionFixture::new().await;
    fixture.authority.now.store(123, Ordering::SeqCst);
    let before = nessa_agent_ports::clock::process_unix_ms();
    let read = fixture
        .call("sessions.get", json!({"sessionId": fixture.id.to_string()}))
        .await;
    let after = nessa_agent_ports::clock::process_unix_ms();
    let stamped = read["payload"]["serverNowMs"].as_u64().unwrap();
    assert!(
        (before..=after).contains(&stamped),
        "{stamped} is not on the process timeline [{before}, {after}]"
    );

    let clock = Arc::new(ViewClock(AtomicU64::new(7_000)));
    fixture.state = fixture.state.clone().with_view_clock(clock.clone());
    let read = fixture
        .call("sessions.get", json!({"sessionId": fixture.id.to_string()}))
        .await;
    assert_eq!(read["payload"]["serverNowMs"], 7_000, "{read}");
    let mut client = fixture.connect();
    let id = client.follow_view("view", &fixture.id).await;
    let first = client.next().await;
    assert_eq!(view(&first)["serverNowMs"], 7_000);
    clock.0.store(9_000, Ordering::SeqCst);
    let changed = fixture
        .call(
            "sessions.setApprovalMode",
            json!({"sessionId": fixture.id.to_string(), "requestId": "mode", "mode": "auto"}),
        )
        .await;
    assert_eq!(changed["ok"], true, "{changed}");
    let frames = client
        .until(&id, |frame| view(frame)["approvalMode"] == "auto")
        .await;
    assert_eq!(view(frames.last().unwrap())["serverNowMs"], 9_000);
    client.close().await;
}

#[tokio::test]
async fn a_long_history_is_read_in_bounded_parts_and_only_forward() {
    let fixture = SubscriptionFixture::new().await;
    let long = fixture.seeded(300).await;
    let mut client = fixture.connect();
    let id = client.follow_view("replay", &long).await;
    let frames = client
        .until(&id, |frame| view(frame)["transcriptState"] == "complete")
        .await;
    assert!(
        frames.len() > 1,
        "more than one bounded read: {}",
        frames.len()
    );
    for pair in frames.windows(2) {
        assert!(position(&pair[0]) < position(&pair[1]), "only forward");
        assert_eq!(view(&pair[0])["transcriptState"], "stale");
    }
    let last = frames.last().unwrap().clone();
    client.close().await;
    let mut client = fixture.connect();
    let again = client.follow_view("again", &long).await;
    let frame = client.told(&again).await;
    assert!(position(&frame) <= position(&last));
    assert_eq!(view(&frame)["sessionId"], long.to_string());
    client.close().await;
}

#[tokio::test]
async fn a_commit_after_the_first_view_is_told() {
    let fixture = SubscriptionFixture::new().await;
    let mut client = fixture.connect();
    let id = client.follow_view("view", &fixture.id).await;
    let first = client.next().await;
    fixture.turn("turn-1").await;
    let frames = client.until(&id, |frame| settled(frame, 1)).await;
    assert!(frames
        .iter()
        .all(|frame| position(frame) >= position(&first)));
    client.close().await;
}

#[tokio::test]
async fn follows_opened_while_turns_run_miss_no_commit() {
    let fixture = Arc::new(SubscriptionFixture::new().await);
    const TURNS: usize = 6;
    let writer = {
        let fixture = fixture.clone();
        tokio::spawn(async move {
            for turn in 1..=TURNS {
                fixture.turn(&format!("turn-{turn}")).await;
                fixture.settled_read(turn).await;
            }
        })
    };
    let mut clients = Vec::new();
    for round in 0..TURNS {
        let mut client = fixture.connect();
        let id = client
            .follow_view(&format!("view-{round}"), &fixture.id)
            .await;
        clients.push((client, id));
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    writer.await.unwrap();
    let expected = fixture.settled_read(TURNS).await;
    for (mut client, id) in clients {
        let frames = client.until(&id, |frame| settled(frame, TURNS)).await;
        for pair in frames.windows(2) {
            assert!(position(&pair[0]) <= position(&pair[1]), "only forward");
        }
        assert_eq!(
            view(frames.last().unwrap())["messages"],
            expected["messages"]
        );
        client.close().await;
    }
}

#[tokio::test]
async fn a_view_not_taken_in_time_ends_the_follow_to_come_back() {
    let fixture = SubscriptionFixture::new().await;
    let mut client = fixture.connect();
    let id = client.follow_view("view", &fixture.id).await;
    client.next().await;
    fixture.stall(&mut client).await;
    fixture.turn("turn-1").await;
    tokio::time::sleep(Duration::from_millis(FOLLOW_WRITE_MS + 1000)).await;
    client.gate.open();
    let (_, before) = client.reply("stall").await;
    assert!(before.is_empty());
    let ended = client.next().await;
    assert_eq!(ended["event"], "follows.ended", "{ended}");
    assert_eq!(ended["payload"], json!({"followId": id, "again": true}));
    client.send("health", "gateway.getHealth", json!({}));
    let (health, _) = client.reply("health").await;
    assert_eq!(health["ok"], true);
    client.nothing_told(&id).await;
    client.close().await;
}

#[tokio::test]
async fn a_slow_caller_that_comes_back_gets_the_newest_view() {
    let fixture = SubscriptionFixture::new().await;
    let mut client = fixture.connect();
    client.follow_view("view", &fixture.id).await;
    let first = client.next().await;
    fixture.stall(&mut client).await;
    fixture.turn("turn-1").await;
    tokio::time::sleep(Duration::from_millis(FOLLOW_WRITE_MS + 1000)).await;
    client.gate.open();
    client.reply("stall").await;
    let ended = client.next().await;
    assert_eq!(ended["payload"]["again"], true, "{ended}");
    let id = client.follow_view("view", &fixture.id).await;
    fixture.turn("turn-2").await;
    let frames = client.until(&id, |frame| settled(frame, 2)).await;
    assert!(frames
        .iter()
        .all(|frame| position(frame) >= position(&first)));
    let replayed = fixture.replayed().await;
    assert_eq!(
        view(frames.last().unwrap())["messages"],
        replayed["messages"]
    );
    client.close().await;
}

#[tokio::test]
async fn one_stalled_socket_delays_no_commit_and_no_other_follow() {
    let fixture = SubscriptionFixture::new().await;
    let mut stalled = fixture.connect();
    stalled.follow_view("view", &fixture.id).await;
    stalled.next().await;
    let mut other = fixture.connect();
    let id = other.follow_view("view", &fixture.id).await;
    other.next().await;
    fixture.stall(&mut stalled).await;
    fixture.turn("turn-1").await;
    fixture.settled_read(1).await;
    other.until(&id, |frame| settled(frame, 1)).await;
    assert!(
        !stalled.socket.is_finished(),
        "the commit and the other socket's frame waited for the stalled socket to be dropped"
    );
    stalled.close().await;
    other.close().await;
}

#[tokio::test]
async fn live_frames_and_a_cold_full_replay_build_the_same_view() {
    let fixture = SubscriptionFixture::new().await;
    let mut client = fixture.connect();
    let id = client.follow_view("view", &fixture.id).await;
    for turn in 1..=4 {
        fixture.turn(&format!("turn-{turn}")).await;
        fixture.settled_read(turn).await;
    }
    let frames = client.until(&id, |frame| settled(frame, 4)).await;
    let live = view(frames.last().unwrap()).clone();
    let replayed = fixture.replayed().await;
    for field in [
        "messages",
        "pending",
        "tools",
        "transcriptState",
        "queueComplete",
        "truncated",
    ] {
        assert_eq!(live[field], replayed[field], "{field}");
    }
    client.close().await;
}

#[tokio::test]
async fn a_revoked_grant_ends_the_follow_before_the_next_read() {
    let fixture = SubscriptionFixture::new().await;
    let mut client = fixture.connect();
    let id = client.follow_view("view", &fixture.id).await;
    client.next().await;
    grants(&fixture.authority, &["machines.read", "agents.read"]);
    fixture
        .service
        .submit(
            fixture.id.clone(),
            caller(&fixture.session, "after-revoke".into()),
            "turn-1".into(),
            SubmittedMessage {
                uploads: Vec::new(),
                text: "question".into(),
                ..SubmittedMessage::default()
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    let frames = client.until(&id, has_ended).await;
    assert_eq!(frames.len(), 1, "no frame read after the revocation");
    let ended = &frames[0];
    assert_eq!(refusal(ended), "not_allowed");
    client.close().await;
}

#[tokio::test]
async fn a_grant_revoked_while_a_read_waits_for_capacity_ends_it_before_the_read() {
    let fixture = SubscriptionFixture::new().await;
    let mut client = fixture.connect();
    let id = client.follow_view("view", &fixture.id).await;
    client.next().await;
    let permits = u32::try_from(fixture.state.limits.requests()).unwrap();
    let held = fixture
        .state
        .admission
        .requests()
        .clone()
        .acquire_many_owned(permits)
        .await
        .unwrap();
    fixture
        .service
        .submit(
            fixture.id.clone(),
            caller(&fixture.session, "while-full".into()),
            "turn-1".into(),
            SubmittedMessage {
                uploads: Vec::new(),
                text: "question".into(),
                ..SubmittedMessage::default()
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    grants(&fixture.authority, &["machines.read", "agents.read"]);
    drop(held);
    let frames = client.until(&id, has_ended).await;
    assert_eq!(
        frames.len(),
        1,
        "nothing read under the revoked grant: {frames:?}"
    );
    assert_eq!(refusal(&frames[0]), "not_allowed");
    client.close().await;
}

#[tokio::test]
async fn an_answer_not_written_by_its_deadline_closes_the_socket() {
    let (captured, _guard) = limit_log();
    let within = Duration::from_millis(FOLLOW_WRITE_MS);
    let fixture = SubscriptionFixture::new().await;
    let settings =
        SessionSettings::new(Duration::from_secs(10), within * 4, Duration::from_secs(1)).unwrap();
    let mut client = connect(
        fixture.state.clone().with_settings(settings),
        &fixture.session,
    );
    fixture.stall(&mut client).await;
    client.send(
        "view",
        "sessions.followView",
        json!({"followId": "view", "sessionId": fixture.id.to_string()}),
    );
    let asked = Instant::now();
    timeout(within * 2, &mut client.socket)
        .await
        .expect("closed by the answer's deadline, before the write timeout")
        .unwrap();
    assert!(asked.elapsed() >= within - Duration::from_secs(1));
    let logged = limit_text(&captured);
    assert!(logged.contains("socket.follow_write_deadline"), "{logged}");
    assert!(!logged.contains("socket.write_timeout"), "{logged}");
}

#[tokio::test]
async fn deleting_the_conversation_ends_its_follow() {
    let fixture = SubscriptionFixture::new_with_wiring(|_, _| {
        crate::conversation::application::ConversationWiring {
            chat_parts: Some(crate::conversation::application::ChatPartsWiring::disabled()),
            ..Default::default()
        }
    })
    .await;
    let mut client = fixture.connect();
    let id = client.follow_view("view", &fixture.id).await;
    client.next().await;
    let deleted = fixture
        .call(
            "sessions.delete",
            json!({"sessionId": fixture.id.to_string(), "requestId": "delete"}),
        )
        .await;
    assert_eq!(deleted["ok"], true, "{deleted}");
    let frames = client.until(&id, has_ended).await;
    let ended = frames.last().unwrap();
    assert_eq!(refusal(ended), "session_deleted");
    client.close().await;
}

#[tokio::test]
async fn nothing_is_told_after_a_stop_is_answered() {
    let fixture = SubscriptionFixture::new().await;
    let mut client = fixture.connect();
    let id = client.follow_view("view", &fixture.id).await;
    client.next().await;
    fixture.turn("turn-1").await;
    let stopped = client.ask("follows.stop", json!({"followId": id})).await;
    assert_eq!(stopped["ok"], true, "{stopped}");
    fixture.turn("turn-2").await;
    client.nothing_told(&id).await;
    let id = client.follow_view(&id, &fixture.id).await;
    assert_eq!(client.told(&id).await["event"], "follows.changed");
    client.close().await;
}

#[tokio::test]
async fn an_overlay_change_without_a_commit_is_delivered() {
    let fixture = SubscriptionFixture::new().await;
    let mut client = fixture.connect();
    let id = client.follow_view("view", &fixture.id).await;
    let first = client.next().await;
    let (release, gate) = oneshot::channel();
    *fixture.provider.mode_gate.lock().unwrap() = Some(gate);
    let service = fixture.service.clone();
    let conversation_id = fixture.id.clone();
    let actor = caller(&fixture.session, "pending-mode".into());
    let changing = tokio::spawn(async move {
        service
            .set_approval_mode(conversation_id, actor, ConversationApprovalMode::Auto)
            .await
    });
    tokio::time::timeout(EXPECTED, fixture.provider.mode_started.notified())
        .await
        .unwrap();
    let frames = client
        .until(&id, |frame| {
            view(frame)["approvalModeChange"]["requestId"] == "pending-mode"
        })
        .await;
    let pending = frames.last().unwrap();
    assert_eq!(view(pending)["approvalMode"], "ask");
    assert_eq!(
        pending["payload"]["change"]["cursor"],
        first["payload"]["change"]["cursor"]
    );
    release.send(()).unwrap();
    assert_eq!(
        changing.await.unwrap().unwrap(),
        ConversationApprovalMode::Auto
    );

    client.close().await;
}

#[tokio::test]
async fn a_confirmed_mode_change_is_delivered_with_its_committed_cursor() {
    let fixture = SubscriptionFixture::new().await;
    let mut client = fixture.connect();
    let id = client.follow_view("view", &fixture.id).await;
    let first = client.next().await;
    assert_eq!(view(&first)["approvalMode"], "ask");
    let changed = fixture
        .call(
            "sessions.setApprovalMode",
            json!({"sessionId": fixture.id.to_string(), "requestId": "mode", "mode": "auto"}),
        )
        .await;
    assert_eq!(changed["ok"], true, "{changed}");
    let frames = client
        .until(&id, |frame| view(frame)["approvalMode"] == "auto")
        .await;
    let cursor = &frames.last().unwrap()["payload"]["change"]["cursor"];
    let prior = &first["payload"]["change"]["cursor"];
    assert_eq!(cursor["incarnation"], prior["incarnation"]);
    assert!(
        cursor["position"].as_str().unwrap().parse::<u64>().unwrap()
            > prior["position"].as_str().unwrap().parse::<u64>().unwrap(),
        "the confirmed configuration must publish its committed progress"
    );
    client.close().await;
}

#[tokio::test]
async fn a_closed_conversation_is_shown_let_go_and_not_opened_again() {
    let fixture = SubscriptionFixture::new().await;
    fixture.turn("e1").await;
    let mut client = fixture.connect();
    let id = client.follow_view("view", &fixture.id).await;
    let open = client
        .until(&id, |frame| {
            settled(frame, 1) && view(frame)["lifecycle"]["phase"] == "attached"
        })
        .await
        .pop()
        .unwrap();
    let closed = fixture
        .call(
            "sessions.close",
            json!({"sessionId": fixture.id.to_string(), "requestId": "close"}),
        )
        .await;
    assert_eq!(closed["ok"], true, "{closed}");
    let let_go = client
        .until(&id, |frame| view(frame)["lifecycle"]["phase"] == "absent")
        .await
        .pop()
        .unwrap();
    assert!(position(&let_go) >= position(&open));
    assert_eq!(view(&let_go)["messages"], view(&open)["messages"]);
    assert_eq!(view(&let_go)["capabilities"]["queue"], false);
    client.nothing_told(&id).await;
    let listed = fixture.call("sessions.list", json!({})).await;
    let row = listed["payload"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["sessionId"] == fixture.id.to_string())
        .cloned()
        .unwrap();
    assert_eq!(row["running"], false, "{row}");
    fixture.turn("e2").await;
    client
        .until(&id, |frame| {
            settled(frame, 2) && view(frame)["lifecycle"]["phase"] == "attached"
        })
        .await;
    client.close().await;
}

#[tokio::test]
async fn a_pending_mode_change_is_shown_not_recovered_by_a_follower() {
    let fixture = SubscriptionFixture::new().await;
    let conversation = fixture.seeded(1).await;
    fixture
        .metadata
        .begin_mode_change(ConversationModeRequest {
            conversation_id: conversation.clone(),
            organization_id: OrganizationId::new("organization").unwrap(),
            request_id: "pending-mode".into(),
            initiator_principal_id: PrincipalId::new("principal").unwrap(),
            initiator_surface_id: "panel".into(),
            prior: ConversationApprovalMode::Ask,
            requested: ConversationApprovalMode::Auto,
            state: ConversationModeRequestState::Pending,
            application: None,
            requested_at_ms: 1_700_000_000_000,
        })
        .await
        .unwrap();
    let opens = fixture.provider.open_calls.load(Ordering::SeqCst);
    let mut client = fixture.connect();
    let id = client.follow_view("view", &conversation).await;
    let first = client.next().await;
    assert_eq!(
        view(&first)["approvalModeChange"]["requestId"],
        "pending-mode",
        "{first}"
    );
    assert_eq!(view(&first)["lifecycle"]["phase"], "absent", "{first}");
    client.nothing_told(&id).await;
    assert_eq!(
        fixture.provider.open_calls.load(Ordering::SeqCst),
        opens,
        "no agent opened"
    );
    client.close().await;
}

#[tokio::test]
async fn a_view_the_caller_may_not_read_ends_refused_and_keeps_no_watch() {
    let fixture = SubscriptionFixture::new().await;
    let held = fixture.storage.committed_watches();
    let mut client = fixture.connect();
    let missing = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
    let id = client.follow_view("missing", &missing).await;
    let ended = client.told(&id).await;
    assert_eq!(refusal(&ended), "session_not_found");
    grants(&fixture.authority, &["machines.read", "agents.read"]);
    let id = client.follow_view("not_allowed", &fixture.id).await;
    assert_eq!(refusal(&client.told(&id).await), "not_allowed");
    timeout(EXPECTED, async {
        while fixture.storage.committed_watches() != held {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("a refused follow keeps no watch");
    client.close().await;
}

#[tokio::test]
async fn closing_the_socket_drops_every_follow() {
    let fixture = SubscriptionFixture::new().await;
    let other = fixture.create().await;
    let before = fixture.storage.committed_watches();
    let mut client = fixture.connect();
    client.follow_view("one", &fixture.id).await;
    client.follow_view("two", &other).await;
    client.follow_list(json!({})).await;
    client.close().await;
    timeout(EXPECTED, async {
        while fixture.storage.committed_watches() != before {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("every follow's watch goes with its socket");
    assert_eq!(
        fixture.state.admission.requests().available_permits(),
        fixture.state.limits.requests()
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "a measurement, not a regression: several minutes"]
async fn measure_commit_to_frame_latency_on_the_largest_realistic_fixture() {
    use nessa_agent_domain::agent_execution::executions::MessageChunk;
    use nessa_agent_ports::agent_execution::executions::ExecutionUpdate;
    const HISTORY_TURNS: usize = 990;
    const LIVE_TURNS: usize = 30;
    let answer = "an answer of about two kilobytes ".repeat(62);
    let fixture = SubscriptionFixture::new().await;
    let reply = |text: &str| {
        fixture
            .provider
            .execution_updates
            .lock()
            .unwrap()
            .push(ExecutionUpdate::Message(MessageChunk::text(text)));
    };
    let built = Instant::now();
    for turn in 1..=HISTORY_TURNS {
        reply(&answer);
        fixture.turn(&format!("history-{turn}")).await;
        fixture.turn_settled(&format!("history-{turn}")).await;
        if turn % 100 == 0 {
            eprintln!("history: {turn} turns after {:?}", built.elapsed());
        }
    }
    let built = built.elapsed();
    let commits = Arc::new(Mutex::new(Vec::<Instant>::new()));
    let mut watch = fixture
        .storage
        .watch_committed(&crate::conversation::application::conversation_session(
            &fixture.id,
        ))
        .unwrap();
    let seen = commits.clone();
    let watching = tokio::spawn(async move {
        while matches!(
            watch.changed().await,
            nessa_agent_ports::agent_execution::sessions::ChangeWatchState::Dirty
        ) {
            seen.lock().unwrap().push(Instant::now());
        }
    });
    let mut client = fixture.connect();
    let opened = Instant::now();
    let id = client.follow_view("view", &fixture.id).await;
    let first = client.next().await;
    let first_frame = opened.elapsed();
    let frame_bytes = serde_json::to_string(&first).unwrap().len();
    let mut latencies = Vec::new();
    for turn in 1..=LIVE_TURNS {
        reply(&answer);
        fixture.turn(&format!("live-{turn}")).await;
        let frames = client
            .until(&id, |frame| {
                frame["event"] == "follows.changed"
                    && view(frame)["messages"]
                        .as_array()
                        .and_then(|all| all.last())
                        .is_some_and(|last| {
                            last["turnId"] == format!("live-{turn}")
                                && last["status"] == "completed"
                        })
            })
            .await;
        let arrived = Instant::now();
        assert!(!frames.is_empty());
        let last_commit = commits
            .lock()
            .unwrap()
            .iter()
            .copied()
            .filter(|at| *at <= arrived)
            .max()
            .unwrap();
        latencies.push(arrived - last_commit);
    }
    latencies.sort();
    let at = |q: f64| latencies[((latencies.len() as f64 - 1.0) * q).round() as usize];
    eprintln!(
        "fixture: {HISTORY_TURNS} turns ({} messages, ~2 KiB answers), built in {built:?}; \
         first frame {first_frame:?} ({frame_bytes} bytes); \
         commit-to-frame over {LIVE_TURNS} live turns: p50 {:?}, p95 {:?}, max {:?}",
        HISTORY_TURNS * 2,
        at(0.5),
        at(0.95),
        latencies.last().unwrap()
    );
    client.close().await;
    watching.abort();
}

#[tokio::test]
async fn spec_follow_033_a_restored_chat_is_another_one() {
    let fixture = SubscriptionFixture::new().await;
    let stores = |name| fixture.state.clone().with_store_incarnation(name);
    let first = nessa_deployment::infrastructure::fresh_incarnation().unwrap();
    let restored = nessa_deployment::infrastructure::fresh_incarnation().unwrap();
    let mut seen = Vec::new();
    for name in [first, first, restored] {
        let mut client = connect(stores(name), &fixture.session);
        client.follow_view("view", &fixture.id).await;
        let told = client.next().await;
        let cursor = &told["payload"]["change"]["cursor"];
        seen.push(cursor["incarnation"].as_str().unwrap().to_owned());
        client.close().await;
    }
    assert_eq!(seen[0], seen[1]);
    assert_ne!(seen[0], seen[2]);
}

#[tokio::test]
async fn a_grant_that_changed_during_a_read_is_asked_for_again() {
    use crate::conversation::application::ShareGrantTransition;
    use crate::conversation::domain::{Capabilities, ShareAccess};
    let share = |to: Capabilities| ShareGrantTransition::Grant(ShareAccess::new(to, None).unwrap());
    let fixture = SubscriptionFixture::new().await;
    fixture.turn("turn-1").await;
    let fixture = fixture.with_devices(this_device(true));
    fixture.grant_to(share(Capabilities::read())).await;
    let owner = fixture.session.clone();
    let mut fixture = fixture
        .signed_in_as_peer(&nessa_types::permissions::person_and(&[]))
        .await;
    let peer = fixture.session.clone();
    let granted = admit_conversation(&fixture.state, &peer, &fixture.id).await;
    let before = Viewer {
        session: peer.clone(),
        proof: granted.unwrap(),
    };
    assert!(before.proof.is_some());
    let mut view = session_follows(&fixture.state, None).view(fixture.id.clone(), None);
    fixture.session = owner;
    fixture.grant_to(share(Capabilities::comment())).await;
    let read = view.read(&before, None).await;
    assert!(matches!(read, Err(NotRead::Again(_))));
    let granted = admit_conversation(&fixture.state, &peer, &fixture.id).await;
    let now = Viewer {
        session: peer,
        proof: granted.unwrap(),
    };
    assert!(view.read(&now, None).await.is_ok());
}
