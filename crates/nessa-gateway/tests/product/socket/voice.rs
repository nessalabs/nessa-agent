// The voice methods at the socket: refused without the manifest's grant,
// shape-checked before anything is kept, `not_supported` without
// voice, and no answer ever holding the key (`docs/design/voice-chat.md`).
use super::*;
use crate::product::chat_access::tests::with_calls;
use nessa_gateway_sessions::voice::application::{
    AuditUnavailable, MintFailure, ReadOutcome, RealtimeProvider, VoiceAudit, VoiceCaller,
    VoiceCalls, VoiceEvent, VoiceRecord,
};
use nessa_gateway_sessions::voice::decision::CallSetup;
use nessa_gateway_sessions::voice::domain::{CallGrant, CallTransport, VoiceKey};
use nessa_vault::application::{SecretStore, SecretUnavailable};

const KEY: &str = "sk-route-test-key";
const CHAT: &str = "00000000-0000-4000-8000-000000000001";

/// The gateway keeps one conversation, `CHAT`.
fn with_chat(state: ProductRouteState) -> ProductRouteState {
    state.with_passive_read(
        Arc::new(UnpairedBinding),
        repository_of(vec![owned_conversation(CHAT, "owner")]),
        Arc::new(GrantedConversation(CHAT.into())),
        Arc::new(conversation_support::ObservedPolicy::default()),
    )
}

#[derive(Default)]
pub(super) struct Memory(pub(super) Mutex<Option<Vec<u8>>>);

impl SecretStore for Memory {
    fn read(&self) -> Result<Option<zeroize::Zeroizing<Vec<u8>>>, SecretUnavailable> {
        Ok(self.0.lock().unwrap().clone().map(zeroize::Zeroizing::new))
    }
    fn write(&self, bytes: &[u8]) -> Result<(), SecretUnavailable> {
        *self.0.lock().unwrap() = Some(bytes.to_vec());
        Ok(())
    }
    fn delete(&self) -> Result<(), SecretUnavailable> {
        *self.0.lock().unwrap() = None;
        Ok(())
    }
}

struct Minting;

#[async_trait::async_trait]
impl RealtimeProvider for Minting {
    async fn mint(&self, _key: &VoiceKey, _setup: &CallSetup) -> Result<CallGrant, MintFailure> {
        Ok(CallGrant {
            transport: CallTransport::Scripted,
            call_url: "ws://127.0.0.1:1/realtime".into(),
            client_secret: "ek_route".into(),
            expires_at_ms: 60_000,
            model: "gpt-realtime".into(),
        })
    }
}

#[derive(Default)]
pub(super) struct Kept(
    pub(super) Mutex<Vec<VoiceRecord>>,
    std::sync::atomic::AtomicBool,
);

impl VoiceAudit for Kept {
    fn record(&self, record: &VoiceRecord) -> Result<(), AuditUnavailable> {
        let refusing = self.1.load(std::sync::atomic::Ordering::SeqCst);
        if refusing && matches!(record.event, VoiceEvent::DecisionRead { .. }) {
            return Err(AuditUnavailable);
        }
        self.0.lock().unwrap().push(record.clone());
        Ok(())
    }
}

pub(super) fn voice() -> (Arc<VoiceCalls>, Arc<Memory>, Arc<Kept>) {
    let memory = Arc::new(Memory::default());
    let kept = Arc::new(Kept::default());
    let calls = Arc::new(VoiceCalls::new(
        memory.clone(),
        Arc::new(Minting),
        kept.clone(),
    ));
    (calls, memory, kept)
}

fn with(id: &str, method: &str, params: Value) -> RequestFrame {
    let mut frame = request(id, method);
    frame.params = params;
    frame
}

fn payload(message: OutgoingMessage) -> Value {
    let OutgoingMessage::Response(response) = message else {
        panic!("response expected");
    };
    assert!(response.ok, "{:?}", response.error);
    response.payload.unwrap()
}

#[tokio::test]
async fn without_voice_every_method_says_it_is_not_configured() {
    let (state, _) = fixture(MembershipRole::Admin);
    let session = authenticate(&state).await;
    assert_eq!(
        code_of(dispatch(&state, &session, request("1", "voice.getStatus")).await),
        "not_supported"
    );
}

#[tokio::test]
async fn a_gateway_without_conversations_starts_no_call() {
    let (calls, _, _) = voice();
    let (state, authority) = fixture(MembershipRole::Admin);
    *authority.snapshot.lock().unwrap() = snapshot_with(
        MembershipRole::Admin,
        MembershipStatus::Active,
        &nessa_types::permissions::work_and(&[]),
    );
    let state = with_calls(&state, calls);
    let session = authenticate(&state).await;
    let start = with("1", "voice.startCall", json!({ "sessionId": CHAT }));
    assert_eq!(
        code_of(dispatch(&state, &session, start).await),
        "not_supported"
    );
}

#[tokio::test]
async fn the_key_methods_need_voice_manage_and_a_call_conversation_write() {
    let (calls, memory, _) = voice();
    let (state, authority) = fixture(MembershipRole::Member);
    let state = with_calls(&with_chat(state), calls);
    *authority.snapshot.lock().unwrap() = snapshot_with(
        MembershipRole::Admin,
        MembershipStatus::Active,
        &owner_without("voice.manage"),
    );
    let session = authenticate(&state).await;
    let save = with("1", "voice.setKey", json!({ "key": KEY }));
    assert_eq!(
        code_of(dispatch(&state, &session, save).await),
        "not_allowed"
    );
    assert!(memory.0.lock().unwrap().is_none());
    // Admitted to start a call; there is no key to start it with.
    let start = with("2", "voice.startCall", json!({ "sessionId": CHAT }));
    assert_eq!(
        code_of(dispatch(&state, &session, start).await),
        "voice_key_missing"
    );
    *authority.snapshot.lock().unwrap() = snapshot_with(
        MembershipRole::Member,
        MembershipStatus::Active,
        &nessa_types::permissions::MANAGE,
    );
    let start = with("3", "voice.startCall", json!({ "sessionId": CHAT }));
    assert_eq!(
        code_of(dispatch(&state, &session, start).await),
        "not_allowed"
    );
}

#[tokio::test]
async fn a_saved_key_is_never_answered_and_shapes_are_checked_first() {
    let (calls, memory, kept) = voice();
    let (state, authority) = fixture(MembershipRole::Admin);
    *authority.snapshot.lock().unwrap() = snapshot_with(
        MembershipRole::Admin,
        MembershipStatus::Active,
        &nessa_types::permissions::work_and(&nessa_types::permissions::MANAGE),
    );
    let state = with_calls(&with_chat(state), calls);
    let session = authenticate(&state).await;
    for (id, params) in [
        ("1", json!({ "key": "has a space" })),
        ("2", json!({ "key": "" })),
        ("3", json!({ "key": KEY, "extra": true })),
    ] {
        let frame = with(id, "voice.setKey", params);
        assert_eq!(
            code_of(dispatch(&state, &session, frame).await),
            "invalid_request"
        );
    }
    assert!(kept.0.lock().unwrap().is_empty());
    let saved = payload(
        dispatch(
            &state,
            &session,
            with("4", "voice.setKey", json!({ "key": KEY })),
        )
        .await,
    );
    assert_eq!(saved["keySaved"], true);
    assert!(!saved.to_string().contains(KEY));
    assert_eq!(memory.0.lock().unwrap().as_deref(), Some(KEY.as_bytes()));
    let status = payload(dispatch(&state, &session, request("5", "voice.getStatus")).await);
    assert!(!status.to_string().contains(KEY));
    // A call names a conversation by its id, or is refused before any record.
    let records = kept.0.lock().unwrap().len();
    let bad = with("6", "voice.startCall", json!({ "sessionId": "not-an-id" }));
    assert_eq!(
        code_of(dispatch(&state, &session, bad).await),
        "invalid_request"
    );
    assert_eq!(kept.0.lock().unwrap().len(), records);
    // The owner may call about a chat it is starting: the window chose its
    // id, and the first thing said starts it.
    let starting = payload(
        dispatch(
            &state,
            &session,
            with(
                "6b",
                "voice.startCall",
                json!({ "sessionId": "00000000-0000-4000-8000-0000000000ff" }),
            ),
        )
        .await,
    );
    assert_eq!(starting["clientSecret"], "ek_route");
    let call = payload(
        dispatch(
            &state,
            &session,
            with("7", "voice.startCall", json!({ "sessionId": CHAT })),
        )
        .await,
    );
    assert_eq!(call["transport"], "scripted");
    assert_eq!(call["clientSecret"], "ek_route");
    assert!(!call.to_string().contains(KEY));
}

#[tokio::test]
async fn a_paired_device_calls_only_about_a_chat_that_exists() {
    let (calls, _memory, kept) = voice();
    let (state, authority) = fixture(MembershipRole::Admin);
    *authority.snapshot.lock().unwrap() = snapshot_with(
        MembershipRole::Admin,
        MembershipStatus::Active,
        &nessa_types::permissions::work_and(&nessa_types::permissions::MANAGE),
    );
    let state = state.with_passive_read(
        Arc::new(RecordBinding),
        repository_of(vec![owned_conversation(CHAT, "owner")]),
        Arc::new(GrantedConversation(CHAT.into())),
        Arc::new(conversation_support::ObservedPolicy::default()),
    );
    let state = with_calls(&state, calls);
    let session = authenticate(&state).await;
    let saved = payload(
        dispatch(
            &state,
            &session,
            with("1", "voice.setKey", json!({ "key": KEY })),
        )
        .await,
    );
    assert_eq!(saved["keySaved"], true);
    let records = kept.0.lock().unwrap().len();
    // Only the owner starts a chat by voice: a device must name one there.
    let missing = with(
        "2",
        "voice.startCall",
        json!({ "sessionId": "00000000-0000-4000-8000-0000000000ff" }),
    );
    let refused = code_of(dispatch(&state, &session, missing).await);
    assert_eq!(refused, "not_allowed");
    assert_eq!(kept.0.lock().unwrap().len(), records);
}

#[tokio::test]
async fn a_decision_read_needs_voice_read_and_a_live_grant() {
    let (calls, _, kept) = voice();
    let (state, authority) = fixture(MembershipRole::Member);
    let state = with_calls(&with_chat(state), calls);
    *authority.snapshot.lock().unwrap() = snapshot_with(
        MembershipRole::Member,
        MembershipStatus::Active,
        &nessa_types::permissions::work_and(&[]),
    );
    let session = authenticate(&state).await;
    let read = |id: &str, params: Value| with(id, "voice.callTool", params);
    let asked = json!({
        "grantId": "00000000-0000-4000-8000-00000000abcd",
        "tool": "read_file",
        "arguments": { "path": "src/main.rs" },
    });
    assert_eq!(
        code_of(dispatch(&state, &session, read("1", asked.clone())).await),
        "not_allowed"
    );
    *authority.snapshot.lock().unwrap() = snapshot_with(
        MembershipRole::Member,
        MembershipStatus::Active,
        &["voice.callTool"],
    );
    for (id, params) in [
        (
            "2",
            json!({ "grantId": "x", "tool": "read_file", "arguments": {} }),
        ),
        (
            "3",
            json!({ "grantId": "00000000-0000-4000-8000-00000000abcd", "tool": "send_to_agent", "arguments": {} }),
        ),
        (
            "4",
            json!({ "grantId": "00000000-0000-4000-8000-00000000abcd", "tool": "read_file", "arguments": { "command": "cat" } }),
        ),
        (
            "4a",
            json!({ "grantId": "00000000-0000-4000-8000-00000000abcd", "tool": "read_file", "arguments": { "path": "é".repeat(1025) } }),
        ),
        (
            "4b",
            json!({ "grantId": "00000000-0000-4000-8000-00000000abcd", "tool": "search_files", "arguments": { "query": "q".repeat(201) } }),
        ),
        (
            "4c",
            json!({ "grantId": "00000000-0000-4000-8000-00000000abcd", "tool": "search_files", "arguments": { "query": "" } }),
        ),
        (
            "4d",
            json!({ "grantId": "00000000-0000-4000-8000-00000000abcd", "tool": "read_file", "arguments": { "offset": 9007199254740992u64 } }),
        ),
    ] {
        assert_eq!(
            code_of(dispatch(&state, &session, read(id, params)).await),
            "invalid_request"
        );
    }
    let ask_id = "a".repeat(32);
    let asked = json!({
        "grantId": "00000000-0000-4000-8000-00000000abcd",
        "askId": ask_id,
        "tool": "read_file",
        "arguments": { "path": "src/main.rs", "offset": 4096 },
    });
    assert_eq!(
        code_of(dispatch(&state, &session, read("5", asked)).await),
        "voice_grant_unknown"
    );
    let refused = kept
        .0
        .lock()
        .unwrap()
        .last()
        .map(|record| record.event.clone());
    assert_eq!(
        refused,
        Some(
            nessa_gateway_sessions::voice::application::VoiceEvent::DecisionRead {
                grant_id: "00000000-0000-4000-8000-00000000abcd".into(),
                conversation_id: None,
                ask_id: ask_id.clone(),
                tool: "read_file",
                target: Some("src/main.rs".into()),
                offset: Some(4096),
                outcome: nessa_gateway_sessions::voice::application::ReadOutcome::NoGrant,
            }
        )
    );
}

#[tokio::test]
async fn a_decision_call_needs_the_conversation_service_to_read_its_ask() {
    let (calls, _, _) = voice();
    let (state, authority) = fixture(MembershipRole::Admin);
    *authority.snapshot.lock().unwrap() = snapshot_with(
        MembershipRole::Admin,
        MembershipStatus::Active,
        &nessa_types::permissions::work_and(&nessa_types::permissions::MANAGE),
    );
    let state = with_calls(&with_chat(state), calls);
    let session = authenticate(&state).await;
    dispatch(
        &state,
        &session,
        with("1", "voice.setKey", json!({ "key": KEY })),
    )
    .await;
    let bad = with("2", "voice.startCall", json!({ "place": "unknown" }));
    assert_eq!(
        code_of(dispatch(&state, &session, bad).await),
        "invalid_request"
    );
    let start = with("3", "voice.startCall", json!({ "place": "decisions" }));
    assert_eq!(
        code_of(dispatch(&state, &session, start).await),
        "not_supported"
    );
}

#[tokio::test]
async fn a_held_read_the_chat_cannot_answer_is_recorded_and_one_unrecorded_is_not_answered() {
    let (calls, _, kept) = voice();
    let (state, authority) = fixture(MembershipRole::Member);
    let state = with_calls(&state, calls.clone());
    *authority.snapshot.lock().unwrap() = snapshot_with(
        MembershipRole::Member,
        MembershipStatus::Active,
        &["voice.callTool"],
    );
    let session = authenticate(&state).await;
    let context = session.context();
    let caller = VoiceCaller {
        organization_id: context.organization_id().as_str().to_owned(),
        principal_id: context.principal_id().as_str().to_owned(),
        credential_id: context.credential_id().as_str().to_owned(),
    };
    calls
        .save_key(caller.clone(), VoiceKey::parse(KEY.as_bytes()).unwrap())
        .await
        .unwrap();
    let ask_id = "a".repeat(32);
    let setup = CallSetup {
        instructions: "brief".into(),
        tools: nessa_gateway_sessions::voice::decision::decisions_tools(),
    };
    let (_, grant_id, _) = calls.start_decisions_call(caller, setup).await.unwrap();
    let asked = json!({
        "grantId": grant_id,
        "askId": ask_id,
        "tool": "search_files",
        "arguments": { "query": "retry" },
    });
    assert_eq!(
        code_of(dispatch(&state, &session, with("1", "voice.callTool", asked.clone())).await),
        "busy"
    );
    let recorded = kept
        .0
        .lock()
        .unwrap()
        .last()
        .map(|record| record.event.clone());
    assert_eq!(
        recorded,
        Some(VoiceEvent::DecisionRead {
            grant_id: grant_id.clone(),
            conversation_id: None,
            ask_id: ask_id.clone(),
            tool: "search_files",
            target: Some("retry".into()),
            offset: None,
            outcome: ReadOutcome::Unavailable,
        })
    );
    assert_eq!(
        code_of(
            dispatch(
                &state,
                &session,
                with("2a", "voice.renewCall", json!({ "grantId": grant_id })),
            )
            .await
        ),
        "not_allowed"
    );
    *authority.snapshot.lock().unwrap() = snapshot_with(
        MembershipRole::Member,
        MembershipStatus::Active,
        &nessa_types::permissions::person_and(&[]),
    );
    let renewed = payload(
        dispatch(
            &state,
            &session,
            with("2", "voice.renewCall", json!({ "grantId": grant_id })),
        )
        .await,
    );
    assert!(renewed["expiresAtMs"].as_u64().unwrap() > 0);
    kept.1.store(true, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(
        code_of(dispatch(&state, &session, with("3", "voice.callTool", asked)).await),
        "audit_unavailable"
    );
    let _ = payload(
        dispatch(
            &state,
            &session,
            with("4", "voice.endCall", json!({ "grantId": grant_id })),
        )
        .await,
    );
    assert_eq!(
        code_of(
            dispatch(
                &state,
                &session,
                with("5", "voice.renewCall", json!({ "grantId": grant_id })),
            )
            .await
        ),
        "voice_grant_unknown"
    );
}
