use super::*;
use nessa_auth::application::session::{SessionEnd, SessionEvent, SessionJournal, SessionRecord};

#[derive(Default)]
pub(super) struct Journal {
    records: std::sync::Mutex<Vec<SessionRecord>>,
    pub(super) broken: std::sync::atomic::AtomicBool,
}

impl SessionJournal for Journal {
    fn record(&self, record: SessionRecord) -> nessa_auth::application::ports::PortFuture<'_, ()> {
        let kept = if self.broken.load(std::sync::atomic::Ordering::SeqCst) {
            Err(AccessError::Unavailable)
        } else {
            self.records.lock().unwrap().push(record);
            Ok(())
        };
        Box::pin(async move { kept })
    }
}

impl Journal {
    fn events(&self) -> Vec<SessionEvent> {
        self.records
            .lock()
            .unwrap()
            .iter()
            .map(|record| record.event)
            .collect()
    }

    pub(super) async fn settled(&self, count: usize) -> Vec<SessionRecord> {
        timeout(Duration::from_secs(1), async {
            loop {
                let records = self.records.lock().unwrap().clone();
                if records.len() >= count {
                    return records;
                }
                tokio::task::yield_now().await;
                crate::timer::clock::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .unwrap()
    }
}

fn journaled(journal: &Arc<Journal>) -> ProductRouteState {
    let (state, _) = fixture(MembershipRole::Member);
    state.with_session_journal(journal.clone())
}

async fn sign_in_answer(peer: &mut TestPeer, credential: &str) -> Message {
    let Message::Text(challenge) = peer.message().await else {
        panic!("challenge expected")
    };
    let challenge: Value = serde_json::from_str(&challenge).unwrap();
    peer.input
        .send(Ok(Message::Text(
            json!({
                "type": "req", "id": "auth", "method": "connection.authenticate",
                "params": {
                    "minVersion": 1, "maxVersion": 1,
                    "nonce": challenge["payload"]["nonce"],
                    "credential": credential,
                    "client": {"id": "nessa-cli"},
                    "surface": {"kind": "cli", "instance": "journal"}
                }
            })
            .to_string()
            .into(),
        )))
        .unwrap();
    peer.message().await
}

async fn sign_in(peer: &mut TestPeer, credential: &str) -> Value {
    let Message::Text(text) = sign_in_answer(peer, credential).await else {
        panic!("answer expected")
    };
    serde_json::from_str(&text).unwrap()
}

#[tokio::test]
async fn a_persons_socket_journals_its_entry_each_denied_call_and_its_end() {
    let journal = Arc::new(Journal::default());
    let (socket, mut peer) = test_socket(None);
    let task = tokio::spawn(handle_socket(socket, journaled(&journal)));
    let ready = sign_in(&mut peer, "secret").await;
    assert_eq!(ready["ok"], true, "{ready}");
    peer.input
        .send(Ok(Message::Text(
            json!({"type": "req", "id": "denied", "method": "credentials.issue", "params": {}})
                .to_string()
                .into(),
        )))
        .unwrap();
    peer.request("allowed");
    let mut answers = Vec::new();
    while answers.len() < 2 {
        if let Message::Text(text) = peer.message().await {
            let value: Value = serde_json::from_str(&text).unwrap();
            if value["type"] == "res" {
                answers.push(value);
            }
        }
    }
    let denied = answers
        .iter()
        .find(|answer| answer["id"] == "denied")
        .unwrap();
    assert_eq!(denied["error"]["code"], "not_allowed", "{denied}");
    drop(peer);
    timeout(Duration::from_secs(1), task)
        .await
        .unwrap()
        .unwrap();
    let records = journal.settled(3).await;
    assert_eq!(
        journal.events(),
        [
            SessionEvent::Entered,
            SessionEvent::Denied,
            SessionEvent::Ended(SessionEnd::Closed)
        ]
    );
    assert!(records.iter().all(|record| {
        record.kind == SessionKind::Person
            && record.session == records[0].session
            && record.principal.as_ref().map(PrincipalId::as_str) == Some("principal")
    }));
    assert_eq!(records[1].method.as_deref(), Some("credentials.issue"));
}

#[tokio::test]
async fn spec_contract_020_a_call_before_sign_in_did_nothing_and_a_refused_sign_in_may_have() {
    let journal = Arc::new(Journal::default());
    let (socket, mut peer) = test_socket(None);
    let task = tokio::spawn(handle_socket(socket, journaled(&journal)));
    let _challenge = peer.message().await;
    let early = json!({"type": "req", "id": "early", "method": "groups.rename", "params": {}});
    peer.input
        .send(Ok(Message::Text(early.to_string().into())))
        .unwrap();
    let Message::Text(refused) = peer.message().await else {
        panic!("a refusal was expected")
    };
    let refused: Value = serde_json::from_str(&refused).unwrap();
    assert_eq!(refused["error"]["code"], "authentication_required");
    assert_eq!(refused["error"]["applied"], "no");
    let _ = task.await;

    let (socket, mut peer) = test_socket(None);
    let task = tokio::spawn(handle_socket(socket, journaled(&journal)));
    let refused = sign_in(&mut peer, "wrong").await;
    assert_eq!(refused["error"]["applied"], "unknown", "{refused}");
    let _ = task.await;
}

#[tokio::test]
async fn a_refused_sign_in_is_journaled_only_when_the_proof_named_a_credential() {
    let journal = Arc::new(Journal::default());
    let (socket, mut peer) = test_socket(None);
    let task = tokio::spawn(handle_socket(socket, journaled(&journal)));
    let refused = sign_in(&mut peer, "wrong").await;
    assert_eq!(refused["error"]["code"], "not_signed_in", "{refused}");
    let _ = task.await;
    assert!(journal.events().is_empty());

    let (state, authority) = fixture(MembershipRole::Member);
    let state = state.with_session_journal(journal.clone());
    revoke(&authority);
    let (socket, mut peer) = test_socket(None);
    let task = tokio::spawn(handle_socket(socket, state));
    let refused = sign_in(&mut peer, "secret").await;
    assert_eq!(refused["error"]["code"], "not_signed_in", "{refused}");
    let _ = task.await;
    let records = journal.settled(1).await;
    assert_eq!(records[0].event.as_str(), "refused");
    assert_eq!(records[0].kind, SessionKind::Person);
    assert_eq!(
        records[0].credential.as_ref().map(CredentialId::as_str),
        Some("credential")
    );
    assert_eq!(
        records[0].principal.as_ref().map(PrincipalId::as_str),
        Some("principal")
    );
}

#[tokio::test]
async fn a_session_whose_entry_cannot_be_journaled_does_not_open() {
    let journal = Arc::new(Journal {
        broken: true.into(),
        ..Journal::default()
    });
    let (socket, mut peer) = test_socket(None);
    let task = tokio::spawn(handle_socket(socket, journaled(&journal)));
    let Message::Close(Some(close)) = sign_in_answer(&mut peer, "secret").await else {
        panic!("the socket closes without a ready answer")
    };
    assert_eq!(close.code, 4010);
    timeout(Duration::from_secs(1), task)
        .await
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn a_window_refused_a_bridge_is_journaled_as_a_denied_dial_before_the_bridge_closes() {
    let journal = Arc::new(Journal::default());
    let (socket, mut peer) = test_socket(None);
    let task = tokio::spawn(crate::product::serve_bridge(
        socket,
        journaled(&journal),
        nessa_auth_pairing::domain::pairing::DeviceKey::new([9; 32]),
    ));
    sign_in_answer(&mut peer, "secret").await;
    timeout(Duration::from_secs(1), task)
        .await
        .unwrap()
        .unwrap();
    drop(peer);
    let records = journal.settled(3).await;
    assert_eq!(
        journal.events(),
        [
            SessionEvent::Entered,
            SessionEvent::Denied,
            SessionEvent::Ended(SessionEnd::Closed)
        ]
    );
    assert_eq!(records[1].method.as_deref(), Some("guests.dial"));
    let target = Some(nessa_auth_pairing::domain::pairing::DeviceKey::new([9; 32]));
    assert_eq!(records[1].bridge, target);
    assert_eq!(records[2].bridge, target);
}

#[tokio::test]
async fn a_bridge_journals_its_end_by_the_cause_its_lease_ended_with() {
    use crate::guest_bridge::application::BridgeEnd;
    use nessa_auth::application::{ports::CredentialEvidence, session::{AuthenticateSession, SessionKind}};
    use nessa_auth_pairing::domain::pairing::DeviceKey;
    let kai = PrincipalId::new("kai").unwrap();
    for (end, journaled_end, initiator) in [
        (None, SessionEnd::Closed, None),
        (Some(BridgeEnd::Replaced), SessionEnd::Replaced, None),
        (Some(BridgeEnd::Unlinked), SessionEnd::Unlinked, None),
        (
            Some(BridgeEnd::RefreshRefused),
            SessionEnd::RefreshRefused,
            None,
        ),
        (
            Some(BridgeEnd::HungUp { by: kai.clone() }),
            SessionEnd::HungUp,
            Some(kai.clone()),
        ),
    ] {
        let journal = Arc::new(Journal::default());
        let state = journaled(&journal);
        let identity = AuthenticateSession {
            policy: state.policy.as_ref(),
            verifier: state.verifier.as_ref(),
            access: state.access.as_ref(),
            clock: state.clock.as_ref(),
        }
        .execute(
            &CredentialEvidence::new(b"secret".to_vec()).unwrap(),
            state.audience(),
        )
        .await
        .unwrap();
        let socket = crate::product::session_journal::SocketJournal::enter(
            &state,
            SessionKind::Person,
            identity,
        )
        .await
        .unwrap();
        let (sender, lease) = watch::channel(None);
        socket.bridging(DeviceKey::new([9; 32]));
        socket.ends_with(lease);
        sender.send(end).unwrap();
        drop(socket);
        let records = journal.settled(2).await;
        assert_eq!(records[1].event, SessionEvent::Ended(journaled_end));
        assert_eq!(records[1].initiator, initiator);
        assert_eq!(records[1].bridge, Some(DeviceKey::new([9; 32])));
    }
}

#[tokio::test]
async fn spec_gwcall_011_a_call_an_area_answers_is_journaled_when_denied() {
    let journal = Arc::new(Journal::default());
    let (socket, mut peer) = test_socket(None);
    let task = tokio::spawn(handle_socket(socket, journaled(&journal)));
    assert_eq!(sign_in(&mut peer, "secret").await["ok"], true);
    let asked = json!({"type": "req", "id": "denied", "method": "groups.list", "params": {}});
    let asked = Message::Text(asked.to_string().into());
    peer.input.send(Ok(asked)).unwrap();
    let denied = loop {
        if let Message::Text(text) = peer.message().await {
            let value: Value = serde_json::from_str(&text).unwrap();
            if value["type"] == "res" {
                break value;
            }
        }
    };
    assert_eq!(denied["error"]["code"], "not_allowed", "{denied}");
    drop(peer);
    timeout(Duration::from_secs(1), task)
        .await
        .unwrap()
        .unwrap();
    let records = journal.settled(3).await;
    let denials: Vec<_> = records
        .iter()
        .filter(|record| record.event == SessionEvent::Denied)
        .map(|record| {
            let who = record.principal.as_ref().map(PrincipalId::as_str);
            (record.method.as_deref(), who)
        })
        .collect();
    assert_eq!(denials, [(Some("groups.list"), Some("principal"))]);
}

struct HeldJournal {
    held: Duration,
    answer: Result<(), AccessError>,
}

impl SessionJournal for HeldJournal {
    fn record(&self, _: SessionRecord) -> nessa_auth::application::ports::PortFuture<'_, ()> {
        Box::pin(async move {
            crate::timer::clock::sleep(self.held).await;
            self.answer
        })
    }
}

async fn slow_sign_in_lines(
    client: Duration,
    held: Duration,
    answer: Result<(), AccessError>,
) -> Vec<String> {
    let (captured, _guard) = limit_log();
    let (state, _) = fixture(MembershipRole::Member);
    let (socket, mut peer) = test_socket(None);
    let task = tokio::spawn(handle_socket(
        socket,
        state.with_session_journal(Arc::new(HeldJournal { held, answer })),
    ));
    crate::timer::clock::sleep(client).await;
    let answered = sign_in_answer(&mut peer, "secret").await;
    assert_eq!(matches!(answered, Message::Text(_)), answer.is_ok());
    drop(peer);
    task.await.unwrap();
    limit_text(&captured)
        .lines()
        .filter(|line| line.contains("signing in was slow"))
        .map(str::to_owned)
        .collect()
}

#[tokio::test(start_paused = true)]
async fn spec_gwstart_007_a_slow_sign_in_says_which_step_took_the_time() {
    let held = Duration::from_secs(5);
    for (answer, signed_in) in [
        (Ok(()), "signed_in=true"),
        (Err(AccessError::Unavailable), "signed_in=false"),
    ] {
        let slow = slow_sign_in_lines(Duration::ZERO, held, answer).await;
        assert_eq!(slow.len(), 1, "{slow:?}");
        for field in [signed_in, "credential_ms=0", "record_ms=500", "standing_ms=0"] {
            assert!(slow[0].contains(field), "{field}: {}", slow[0]);
        }
        assert!(!slow[0].contains("secret") && !slow[0].contains("principal"));
    }
}

#[tokio::test(start_paused = true)]
async fn spec_gwstart_007_a_slow_client_or_a_quick_sign_in_leaves_no_line() {
    for (client, held) in [(5_000, 0), (0, 900)] {
        let slow = slow_sign_in_lines(
            Duration::from_millis(client),
            Duration::from_millis(held),
            Ok(()),
        )
        .await;
        assert!(slow.is_empty(), "{slow:?}");
    }
}
