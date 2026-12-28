use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth_ports::application::ports::Clock;
use nessa_auth_ports::domain::{MembershipRole, OrganizationId, PrincipalId};
use nessa_contract_sessions::methods::{VoiceEndCall, VoiceStartCall};
use nessa_contract_sessions::shapes::{VoiceCallLeaseParams, VoiceCallPlace, VoiceStartCallParams};
use nessa_conversation::application::{
    ConversationCaller, ConversationLimits, RequestedConversation,
};
use nessa_conversation_stores::conversation_test_support::fixture_with_summaries_and_wiring;
use nessa_gateway_frame::testing::{owner, person, SignedIn};
use nessa_gateway_frame::Handle;
use nessa_gateway_sessions::contract_tests::an_ask;
use nessa_gateway_sessions::stand_ins::{
    KeptReads, StandInCallDoor, StandInDoor, StandInPhone, StandInPlaces, StandInTimes,
    StandInUploadDoor,
};
use nessa_gateway_sessions::voice::application::{
    AuditUnavailable, MintFailure, RealtimeProvider, VoiceAudit, VoiceCalls, VoiceRecord,
};
use nessa_gateway_sessions::voice::decision::CallSetup;
use nessa_gateway_sessions::voice::domain::{CallGrant, CallTransport, VoiceKey};
use nessa_gateway_sessions::SessionsArea;
use nessa_session_view::domain::ConversationId;
use nessa_session_view::view::OwnerDecision;
use nessa_vault::application::{SecretStore, SecretUnavailable};
use zeroize::Zeroizing;

struct Key;

impl SecretStore for Key {
    fn read(&self) -> Result<Option<Zeroizing<Vec<u8>>>, SecretUnavailable> {
        Ok(Some(Zeroizing::new(b"sk-1".to_vec())))
    }

    fn write(&self, _: &[u8]) -> Result<(), SecretUnavailable> {
        Err(SecretUnavailable::Unavailable)
    }

    fn delete(&self) -> Result<(), SecretUnavailable> {
        Err(SecretUnavailable::Unavailable)
    }
}

struct Provider;

#[async_trait]
impl RealtimeProvider for Provider {
    async fn mint(&self, _: &VoiceKey, _: &CallSetup) -> Result<CallGrant, MintFailure> {
        Ok(CallGrant {
            transport: CallTransport::Scripted,
            call_url: String::new(),
            client_secret: "short-lived".to_owned(),
            expires_at_ms: 1,
            model: String::new(),
        })
    }
}

struct Audit;

impl VoiceAudit for Audit {
    fn record(&self, _: &VoiceRecord) -> Result<(), AuditUnavailable> {
        Ok(())
    }
}

struct Stopped;

impl Clock for Stopped {
    fn unix_milliseconds(&self) -> u64 {
        1
    }
}

#[tokio::test]
async fn spec_sessarea_018_the_service_knows_the_call() {
    let calls = Arc::new(VoiceCalls::new(
        Arc::new(Key),
        Arc::new(Provider),
        Arc::new(Audit),
    ));
    let (service, _, summaries) = fixture_with_summaries_and_wiring(
        ConversationLimits::default(),
        nessa_conversation::application::ConversationWiring {
            voice_lease_authority: Some(calls.clone()),
            ..Default::default()
        },
    );
    let by = ConversationCaller {
        organization_id: OrganizationId::new("org").unwrap(),
        principal_id: PrincipalId::new("person").unwrap(),
        surface_id: "panel".to_owned(),
        action_id: "ask".to_owned(),
        person: None,
    };
    let chat = ConversationId::new("6ba7b810-9dad-41d1-80b4-00c04fd430c8").unwrap();
    let asked = RequestedConversation::default();
    let made = service.create(chat.clone(), by.clone(), asked);
    made.await.unwrap();
    summaries.decisions.lock().unwrap().insert(
        chat.clone(),
        vec![OwnerDecision {
            ask: an_ask(&by, 'a', true),
            outcome: None,
            auto_pick_paused: false,
            auto_pick_due_at_ms: None,
            can_show_anyway: false,
        }],
    );
    let paused = || async {
        let read = service.decisions(chat.clone(), by.clone()).await.unwrap();
        read.decisions[0].auto_pick_paused
    };
    let voice = SessionsArea {
        door: Arc::new(StandInDoor::default()),
        call_door: Arc::new(StandInCallDoor::default()),
        phone: Arc::new(StandInPhone::default()),
        views: Arc::new(KeptReads::default()),
        times: Arc::new(StandInTimes::default()),
        places: Arc::new(StandInPlaces::default()),
        upload_door: Arc::new(StandInUploadDoor::default()),
        calls: Some(calls),
        service: Some(service.clone()),
        rules: None,
        issues: None,
        teams: None,
        attachments: None,
        access: Arc::new(SignedIn::now("person", "org", MembershipRole::Member)),
        clock: Arc::new(Stopped),
    }
    .voice();
    let caller = owner(person("person", "org"));

    assert!(!paused().await);
    let params = VoiceStartCallParams {
        session_id: None,
        place: Some(VoiceCallPlace::Decisions),
    };
    let started = Handle::<VoiceStartCall>::handle(&voice, &caller, params).await;
    let grant_id = started.ok().and_then(|call| call.grant_id).unwrap();
    assert!(paused().await);
    let ended = Handle::<VoiceEndCall>::handle(&voice, &caller, VoiceCallLeaseParams { grant_id });
    assert!(ended.await.is_ok());
    assert!(!paused().await);
    let kept = summaries.decisions.lock().unwrap()[&chat][0].ask.clone();
    assert!(kept.call_pause_ended_at_ms.is_some());
}
