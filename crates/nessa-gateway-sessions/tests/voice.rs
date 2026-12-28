use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use nessa_auth_ports::domain::{OrganizationId, PrincipalId};
use nessa_contract_sessions::methods::{
    VoiceCallTool, VoiceDeleteKey, VoiceEndCall, VoiceGetStatus, VoiceRenewCall, VoiceSetKey,
    VoiceStartCall,
};
use nessa_contract_sessions::methods::{
    VoiceCallToolError, VoiceDeleteKeyError, VoiceEndCallError, VoiceGetStatusError,
    VoiceRenewCallError, VoiceSetKeyError, VoiceStartCallError,
};
use nessa_contract_sessions::shapes::{
    VoiceCall, VoiceCallLeaseParams, VoiceCallPlace, VoiceCallToolParams, VoiceCallToolResult,
    VoiceReadArguments, VoiceReadTool, VoiceSetKeyParams, VoiceStartCallParams,
};
use nessa_conversation::application::{
    ConversationCaller, DecisionForCall, VoiceRead as Read, VoiceReadAnswer,
};
use nessa_gateway_frame::testing::{owner, person};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_gateway_sessions::contract_tests::an_ask;
use nessa_gateway_sessions::stand_ins::{KeptDecisions, Paused, StandInCallDoor};
use nessa_gateway_sessions::voice::application::{
    AuditUnavailable, MintFailure, ReadOutcome, RealtimeProvider, VoiceAudit, VoiceCalls,
    VoiceEvent, VoiceRecord,
};
use nessa_gateway_sessions::voice::decision::CallSetup;
use nessa_gateway_sessions::voice::domain::{CallGrant, CallTransport, VoiceKey};
use nessa_gateway_sessions::{DecisionsUnread, NoConversations, Shut, VoiceArea};
use nessa_product_values::{NoParams, SharedRefusal};
use nessa_session_view::domain::ConversationId;
use nessa_vault::application::{SecretStore, SecretUnavailable};
use zeroize::Zeroizing;

const CHAT: &str = "6ba7b810-9dad-41d1-80b4-00c04fd430c8";
const OTHER_CHAT: &str = "6ba7b810-9dad-41d1-80b4-00c04fd430c9";
const NO_GRANT: &str = "6ba7b810-9dad-41d1-80b4-00c04fd43000";

#[derive(Default)]
struct Secret {
    kept: Mutex<Option<Vec<u8>>>,
    refuses: Mutex<Option<SecretUnavailable>>,
}

impl Secret {
    fn allowed(&self) -> Result<(), SecretUnavailable> {
        (*self.refuses.lock().unwrap()).map_or(Ok(()), Err)
    }
}

impl SecretStore for Secret {
    fn read(&self) -> Result<Option<Zeroizing<Vec<u8>>>, SecretUnavailable> {
        self.allowed()?;
        Ok(self.kept.lock().unwrap().clone().map(Zeroizing::new))
    }

    fn write(&self, bytes: &[u8]) -> Result<(), SecretUnavailable> {
        self.allowed()?;
        *self.kept.lock().unwrap() = Some(bytes.to_vec());
        Ok(())
    }

    fn delete(&self) -> Result<(), SecretUnavailable> {
        self.allowed()?;
        *self.kept.lock().unwrap() = None;
        Ok(())
    }
}

#[derive(Default)]
struct Provider {
    refuses: Mutex<Option<MintFailure>>,
    told: Mutex<Vec<CallSetup>>,
}

#[async_trait]
impl RealtimeProvider for Provider {
    async fn mint(&self, _: &VoiceKey, setup: &CallSetup) -> Result<CallGrant, MintFailure> {
        self.told.lock().unwrap().push(setup.clone());
        if let Some(why) = *self.refuses.lock().unwrap() {
            return Err(why);
        }
        Ok(CallGrant {
            transport: CallTransport::Scripted,
            call_url: "https://voice.test/call".to_owned(),
            client_secret: "short-lived".to_owned(),
            expires_at_ms: 60_000,
            model: "voice-model".to_owned(),
        })
    }
}

#[derive(Default)]
struct Audit {
    records: Mutex<Vec<VoiceRecord>>,
    room_for: Mutex<Option<usize>>,
}

impl VoiceAudit for Audit {
    fn record(&self, record: &VoiceRecord) -> Result<(), AuditUnavailable> {
        if let Some(left) = self.room_for.lock().unwrap().as_mut() {
            *left = left.checked_sub(1).ok_or(AuditUnavailable)?;
        }
        self.records.lock().unwrap().push(record.clone());
        Ok(())
    }
}

impl Audit {
    fn events(&self) -> Vec<VoiceEvent> {
        let records = self.records.lock().unwrap();
        records.iter().map(|record| record.event.clone()).collect()
    }
}

struct Setup {
    area: VoiceArea,
    calls: Arc<VoiceCalls>,
    door: Arc<StandInCallDoor>,
    decisions: Arc<KeptDecisions>,
    secret: Arc<Secret>,
    provider: Arc<Provider>,
    audit: Arc<Audit>,
}

fn setup(door: StandInCallDoor) -> Setup {
    let door = Arc::new(door);
    let decisions = Arc::new(KeptDecisions::default());
    let secret = Arc::new(Secret::default());
    *secret.kept.lock().unwrap() = Some(b"sk-1".to_vec());
    let provider = Arc::new(Provider::default());
    let audit = Arc::new(Audit::default());
    let calls = Arc::new(VoiceCalls::new(
        secret.clone(),
        provider.clone(),
        audit.clone(),
    ));
    Setup {
        area: VoiceArea {
            calls: Some(calls.clone()),
            door: door.clone(),
            decisions: decisions.clone(),
            pause: decisions.clone(),
        },
        calls,
        door,
        decisions,
        secret,
        provider,
        audit,
    }
}

fn open() -> Setup {
    setup(StandInCallDoor::default())
}

fn caller(principal: &str) -> Caller {
    owner(person(principal, "org"))
}

fn chat(id: &str) -> ConversationId {
    ConversationId::new(id).unwrap()
}

fn acting(principal: &str) -> ConversationCaller {
    ConversationCaller {
        organization_id: OrganizationId::new("org").unwrap(),
        principal_id: PrincipalId::new(principal).unwrap(),
        surface_id: "panel".to_owned(),
        action_id: "ask".to_owned(),
        person: None,
    }
}

fn ask_id(key: char) -> String {
    key.to_string().repeat(32)
}

fn asks(setup: &Setup, id: &str, key: char) {
    let owner = acting("person");
    let ask = an_ask(&owner, key, true);
    let decision = DecisionForCall {
        conversation_id: chat(id),
        title: "A chat".to_owned(),
        blocking: true,
        ask,
        chat: String::new(),
        folder: true,
    };
    setup.decisions.put(&owner, decision);
}

#[derive(Debug, PartialEq, Eq)]
struct Call {
    secret_handed_over: bool,
    grant_id: Option<String>,
    lease_expires_at: Option<u64>,
}

type Started = Result<Call, Refused<VoiceStartCallError>>;

async fn start(setup: &Setup, id: Option<&str>, place: Option<VoiceCallPlace>) -> Started {
    let params = VoiceStartCallParams {
        session_id: id.map(ToOwned::to_owned),
        place,
        window_tools: None,
    };
    let started: VoiceCall =
        Handle::<VoiceStartCall>::handle(&setup.area, &caller("person"), params).await?;
    Ok(Call {
        secret_handed_over: started.client_secret == "short-lived",
        grant_id: started.grant_id,
        lease_expires_at: started.lease_expires_at_ms,
    })
}

async fn about(setup: &Setup, id: &str) -> Started {
    start(setup, Some(id), None).await
}

async fn over_decisions(setup: &Setup) -> Started {
    start(setup, None, Some(VoiceCallPlace::Decisions)).await
}

async fn grant(setup: &Setup) -> String {
    let started = over_decisions(setup).await.expect("a call");
    started.grant_id.expect("a grant")
}

fn no_arguments() -> VoiceReadArguments {
    VoiceReadArguments {
        path: None,
        offset: None,
        query: None,
    }
}

type Answered = Result<(String, Option<u64>), Refused<VoiceCallToolError>>;

async fn read_with(
    setup: &Setup,
    principal: &str,
    grant_id: &str,
    ask: &str,
    tool: VoiceReadTool,
    arguments: VoiceReadArguments,
) -> Answered {
    let params = VoiceCallToolParams {
        grant_id: grant_id.to_owned(),
        ask_id: ask.to_owned(),
        tool,
        arguments,
    };
    let answered: VoiceCallToolResult =
        Handle::<VoiceCallTool>::handle(&setup.area, &caller(principal), params).await?;
    Ok((answered.text, answered.next))
}

async fn read_file(setup: &Setup, grant_id: &str, ask: &str) -> Answered {
    let arguments = VoiceReadArguments {
        path: Some("src/main.rs".to_owned()),
        offset: Some(4),
        query: None,
    };
    let tool = VoiceReadTool::ReadFile;
    read_with(setup, "person", grant_id, ask, tool, arguments).await
}

fn a_file_read(grant_id: &str, chat: Option<&str>, outcome: ReadOutcome) -> VoiceEvent {
    VoiceEvent::DecisionRead {
        grant_id: grant_id.to_owned(),
        conversation_id: chat.map(ToOwned::to_owned),
        ask_id: ask_id('a'),
        tool: "read_file",
        target: Some("src/main.rs".to_owned()),
        offset: Some(4),
        outcome,
    }
}

fn lease(grant_id: &str) -> VoiceCallLeaseParams {
    VoiceCallLeaseParams {
        grant_id: grant_id.to_owned(),
    }
}

async fn end(setup: &Setup, principal: &str, id: &str) -> Result<(), Refused<VoiceEndCallError>> {
    Handle::<VoiceEndCall>::handle(&setup.area, &caller(principal), lease(id))
        .await
        .map(|_| ())
}

async fn renew(
    setup: &Setup,
    principal: &str,
    id: &str,
) -> Result<u64, Refused<VoiceRenewCallError>> {
    Handle::<VoiceRenewCall>::handle(&setup.area, &caller(principal), lease(id))
        .await
        .map(|renewed| renewed.expires_at_ms)
}

async fn save(setup: &Setup, key: &str) -> Result<bool, Refused<VoiceSetKeyError>> {
    let params = VoiceSetKeyParams {
        key: key.to_owned(),
    };
    Handle::<VoiceSetKey>::handle(&setup.area, &caller("person"), params)
        .await
        .map(|status| status.key_saved)
}

async fn forget(setup: &Setup) -> Result<bool, Refused<VoiceDeleteKeyError>> {
    Handle::<VoiceDeleteKey>::handle(&setup.area, &caller("person"), NoParams {})
        .await
        .map(|status| status.key_saved)
}

async fn status(setup: &Setup) -> Result<bool, Refused<VoiceGetStatusError>> {
    Handle::<VoiceGetStatus>::handle(&setup.area, &caller("person"), NoParams {})
        .await
        .map(|status| status.key_saved)
}

#[tokio::test]
async fn spec_voicecall_002_window_tools_are_told_only_to_a_caller_that_asks_for_them() {
    let setup = open();
    for (window_tools, wanted) in [
        (None, CallSetup::chat()),
        (Some(false), CallSetup::chat()),
        (Some(true), CallSetup::chat_in_window()),
    ] {
        let params = VoiceStartCallParams {
            session_id: Some(CHAT.to_owned()),
            place: None,
            window_tools,
        };
        let started =
            Handle::<VoiceStartCall>::handle(&setup.area, &caller("person"), params).await;
        assert!(started.is_ok());
        assert_eq!(
            setup.provider.told.lock().unwrap().last(),
            Some(&wanted),
            "windowTools {window_tools:?}"
        );
    }
}

#[tokio::test]
async fn spec_sessarea_017_let_in() {
    let setup = open();
    let call = about(&setup, CHAT).await.expect("a call");
    assert!(call.secret_handed_over);
    assert_eq!((call.grant_id, call.lease_expires_at), (None, None));
    assert_eq!(setup.door.called(), [("person".to_owned(), chat(CHAT))]);
    let about_it = || CHAT.to_owned();
    assert_eq!(
        setup.audit.events(),
        [
            VoiceEvent::CallRequested {
                conversation_id: about_it()
            },
            VoiceEvent::CallMinted {
                conversation_id: about_it()
            },
        ]
    );
    let record = setup.audit.records.lock().unwrap()[0].caller.clone();
    let expected = caller("person");
    assert_eq!(record.organization_id, "org");
    assert_eq!(record.principal_id, "person");
    assert_eq!(record.credential_id, expected.credential().as_str());
    assert!(setup.decisions.paused().is_empty());
}

#[tokio::test]
async fn spec_sessarea_017_shut() {
    let shared = Refused::Shared;
    let because = Refused::Because;
    for (why, told) in [
        (Shut::NotAllowed, shared(SharedRefusal::NotAllowed)),
        (Shut::NotSignedIn, shared(SharedRefusal::NotSignedIn)),
        (Shut::Unavailable, shared(SharedRefusal::Unavailable)),
        (
            Shut::Because("session_not_found"),
            because(VoiceStartCallError::SessionNotFound),
        ),
        (
            Shut::Because("session_deleted"),
            because(VoiceStartCallError::SessionDeleted),
        ),
        (
            Shut::Because("not_supported"),
            shared(SharedRefusal::NotSupported),
        ),
        (
            Shut::Because("a_code_nobody_listed"),
            shared(SharedRefusal::Unavailable),
        ),
    ] {
        let setup = setup(StandInCallDoor::shut(why));
        assert_eq!(about(&setup, CHAT).await, Err(told));
        assert!(setup.audit.events().is_empty());
        assert!(setup.provider.told.lock().unwrap().is_empty());
    }
}

#[tokio::test]
async fn spec_sessarea_017_one_thing_to_talk_about() {
    let setup = open();
    let decisions = Some(VoiceCallPlace::Decisions);
    for (id, place) in [
        (None, None),
        (Some(CHAT), decisions),
        (Some("not a chat"), None),
    ] {
        assert_eq!(
            start(&setup, id, place).await,
            Err(Refused::Shared(SharedRefusal::InvalidRequest))
        );
    }
    assert!(setup.door.called().is_empty());
    assert!(setup.audit.events().is_empty());
}

#[tokio::test]
async fn spec_sessarea_018_only_readable_chats() {
    let setup = setup(StandInCallDoor::closed_to(chat(OTHER_CHAT)));
    asks(&setup, CHAT, 'a');
    asks(&setup, OTHER_CHAT, 'b');
    over_decisions(&setup).await.expect("a call");
    let told = setup.provider.told.lock().unwrap()[0].instructions.clone();
    assert!(told.contains(&ask_id('a')));
    assert!(!told.contains(&ask_id('b')));
    assert_eq!(setup.door.read().len(), 2);
}

#[tokio::test]
async fn spec_sessarea_018_paused_once_started() {
    let setup = open();
    let call = over_decisions(&setup).await.expect("a call");
    assert!(call.grant_id.is_some() && call.lease_expires_at.is_some());
    assert_eq!(
        setup.decisions.paused(),
        [Paused::Began("person".to_owned())]
    );
}

#[tokio::test]
async fn spec_sessarea_018_not_started_not_paused() {
    let setup = open();
    *setup.provider.refuses.lock().unwrap() = Some(MintFailure::Rejected);
    assert_eq!(
        over_decisions(&setup).await,
        Err(Refused::Because(VoiceStartCallError::VoiceKeyRejected))
    );
    assert!(setup.decisions.paused().is_empty());
}

#[tokio::test]
async fn spec_sessarea_018_a_grant_not_recorded() {
    let setup = open();
    *setup.audit.room_for.lock().unwrap() = Some(2);
    assert_eq!(
        over_decisions(&setup).await,
        Err(Refused::Unknown(VoiceStartCallError::AuditUnavailable))
    );
    assert_eq!(setup.provider.told.lock().unwrap().len(), 1);
    assert!(setup.decisions.paused().is_empty());
}

#[tokio::test]
async fn spec_sessarea_019_answered_and_recorded() {
    let setup = open();
    asks(&setup, CHAT, 'a');
    let grant_id = grant(&setup).await;
    setup.decisions.answers(Ok(VoiceReadAnswer {
        text: "fn main".to_owned(),
        next: Some(11),
        refused: None,
    }));
    setup.decisions.answers(Ok(VoiceReadAnswer {
        text: "No such file.".to_owned(),
        next: None,
        refused: Some("not_found"),
    }));
    let first = read_file(&setup, &grant_id, &ask_id('a')).await.unwrap();
    assert_eq!(first, ("fn main".to_owned(), Some(11)));
    let second = read_file(&setup, &grant_id, &ask_id('a')).await.unwrap();
    assert_eq!(second, ("No such file.".to_owned(), None));
    let asked = Read::File {
        path: "src/main.rs".to_owned(),
        offset: 4,
    };
    assert_eq!(setup.decisions.read(), [asked.clone(), asked]);
    let events = setup.audit.events();
    assert_eq!(
        events[events.len() - 2..],
        [
            a_file_read(&grant_id, Some(CHAT), ReadOutcome::Answered),
            a_file_read(&grant_id, Some(CHAT), ReadOutcome::Refused("not_found")),
        ]
    );
}

#[tokio::test]
async fn spec_sessarea_019_each_tool_reads_what_it_names() {
    let setup = open();
    asks(&setup, CHAT, 'a');
    let grant_id = grant(&setup).await;
    let named = |path: Option<&str>, offset, query: Option<&str>| VoiceReadArguments {
        path: path.map(ToOwned::to_owned),
        offset,
        query: query.map(ToOwned::to_owned),
    };
    let path = || "src".to_owned();
    for (tool, arguments, asked, target) in [
        (
            VoiceReadTool::ReadSession,
            named(None, Some(2), None),
            Read::Chat { skip: 2 },
            None,
        ),
        (
            VoiceReadTool::ListChanges,
            named(None, None, None),
            Read::Changes,
            None,
        ),
        (
            VoiceReadTool::ReadChange,
            named(Some("src"), Some(3), None),
            Read::Change {
                path: path(),
                offset: 3,
            },
            Some("src"),
        ),
        (
            VoiceReadTool::ListFiles,
            named(None, None, None),
            Read::Files {
                path: String::new(),
            },
            Some(""),
        ),
        (
            VoiceReadTool::SearchFiles,
            named(None, None, Some("retry")),
            Read::Search {
                query: "retry".to_owned(),
            },
            Some("retry"),
        ),
    ] {
        let ask = ask_id('a');
        let answered = read_with(&setup, "person", &grant_id, &ask, tool, arguments).await;
        assert!(answered.is_ok(), "{tool:?}");
        assert_eq!(setup.decisions.read().last(), Some(&asked));
        let Some(VoiceEvent::DecisionRead {
            tool: recorded,
            target: about,
            ..
        }) = setup.audit.events().pop()
        else {
            panic!("{tool:?} was not recorded");
        };
        assert_eq!((recorded, about.as_deref()), (tool.as_str(), target));
    }
}

#[tokio::test]
async fn spec_sessarea_019_no_live_grant() {
    let setup = open();
    asks(&setup, CHAT, 'a');
    let grant_id = grant(&setup).await;
    let unknown = Err(Refused::Because(VoiceCallToolError::VoiceGrantUnknown));
    assert_eq!(read_file(&setup, NO_GRANT, &ask_id('a')).await, unknown);
    let last = setup.audit.events().pop();
    let refused = a_file_read(NO_GRANT, None, ReadOutcome::NoGrant);
    assert_eq!(last, Some(refused));

    let ask = ask_id('a');
    let tool = VoiceReadTool::ReadSession;
    let theirs = read_with(&setup, "another", &grant_id, &ask, tool, no_arguments()).await;
    assert_eq!(theirs, unknown);
    end(&setup, "person", &grant_id).await.expect("it ends");
    assert_eq!(read_file(&setup, &grant_id, &ask).await, unknown);
    assert!(setup.decisions.read().is_empty());
}

#[tokio::test]
async fn spec_sessarea_019_nothing_to_read() {
    let not_waiting = VoiceCallToolError::DecisionNotWaiting;
    let not_found = VoiceCallToolError::SessionNotFound;
    let shared = SharedRefusal::Unavailable;
    for (unread, told, outcome) in [
        (
            DecisionsUnread::NotWaiting,
            Refused::Because(not_waiting),
            ReadOutcome::Refused("decision_not_waiting"),
        ),
        (
            DecisionsUnread::NotFound,
            Refused::Because(not_found),
            ReadOutcome::Refused("session_not_found"),
        ),
        (
            DecisionsUnread::Unavailable,
            Refused::Shared(shared),
            ReadOutcome::Unavailable,
        ),
    ] {
        let setup = open();
        asks(&setup, CHAT, 'a');
        let grant_id = grant(&setup).await;
        setup.decisions.answers(Err(unread));
        let answered = read_file(&setup, &grant_id, &ask_id('a')).await;
        assert_eq!(answered, Err(told));
        let recorded = a_file_read(&grant_id, None, outcome);
        assert_eq!(setup.audit.events().pop(), Some(recorded));
    }
}

#[tokio::test]
async fn spec_sessarea_019_a_chat_not_theirs_to_read() {
    let setup = setup(StandInCallDoor::shut(Shut::Because("session_not_found")));
    asks(&setup, CHAT, 'a');
    let grant_id = grant(&setup).await;
    assert_eq!(
        read_file(&setup, &grant_id, &ask_id('a')).await,
        Err(Refused::Because(VoiceCallToolError::SessionNotFound))
    );
    assert!(setup.decisions.read().is_empty());
    let recorded = a_file_read(&grant_id, None, ReadOutcome::Refused("session_not_found"));
    assert_eq!(setup.audit.events().pop(), Some(recorded));
}

#[tokio::test]
async fn spec_sessarea_019_not_recorded_not_answered() {
    let setup = open();
    asks(&setup, CHAT, 'a');
    let grant_id = grant(&setup).await;
    *setup.audit.room_for.lock().unwrap() = Some(0);
    assert_eq!(
        read_file(&setup, &grant_id, &ask_id('a')).await,
        Err(Refused::Because(VoiceCallToolError::AuditUnavailable))
    );
}

#[tokio::test]
async fn spec_sessarea_019_a_read_that_makes_no_sense() {
    let setup = open();
    asks(&setup, CHAT, 'a');
    let grant_id = grant(&setup).await;
    let before = setup.audit.events().len();
    let invalid = Err(Refused::Shared(SharedRefusal::InvalidRequest));
    assert_eq!(read_file(&setup, "x", &ask_id('a')).await, invalid);
    assert_eq!(read_file(&setup, &grant_id, "x").await, invalid);
    assert_eq!(setup.audit.events().len(), before);

    let bad = |change: fn(&mut VoiceReadArguments)| {
        let mut arguments = no_arguments();
        change(&mut arguments);
        arguments
    };
    let tool = VoiceReadTool::SearchFiles;
    for (arguments, target) in [
        (bad(|bad| bad.query = Some(String::new())), None),
        (bad(|bad| bad.query = Some("q".repeat(201))), None),
        (bad(|bad| bad.path = Some("é".repeat(1025))), None),
        (bad(|bad| bad.offset = Some(1 << 53)), None),
        (bad(|bad| bad.query = Some("  ".to_owned())), Some("  ")),
        (no_arguments(), None),
    ] {
        let ask = ask_id('a');
        let answered = read_with(&setup, "person", &grant_id, &ask, tool, arguments).await;
        assert_eq!(answered, invalid);
        let recorded = VoiceEvent::DecisionRead {
            grant_id: grant_id.clone(),
            conversation_id: None,
            ask_id: ask,
            tool: "search_files",
            target: target.map(ToOwned::to_owned),
            offset: None,
            outcome: ReadOutcome::Refused("invalid_request"),
        };
        assert_eq!(setup.audit.events().pop(), Some(recorded));
    }
    assert!(setup.decisions.read().is_empty());
}

#[tokio::test]
async fn spec_sessarea_020_only_who_began_it() {
    let setup = open();
    let grant_id = grant(&setup).await;
    let not_renewed = Err(Refused::Because(VoiceRenewCallError::VoiceGrantUnknown));
    let not_ended = Err(Refused::Because(VoiceEndCallError::VoiceGrantUnknown));
    assert_eq!(renew(&setup, "another", &grant_id).await, not_renewed);
    assert_eq!(end(&setup, "another", &grant_id).await, not_ended);
    assert!(renew(&setup, "person", &grant_id).await.is_ok());
    assert_eq!(end(&setup, "person", &grant_id).await, Ok(()));
    assert_eq!(renew(&setup, "person", &grant_id).await, not_renewed);
    assert_eq!(end(&setup, "person", &grant_id).await, not_ended);

    let invalid = SharedRefusal::InvalidRequest;
    assert_eq!(
        renew(&setup, "person", "x").await,
        Err(Refused::Shared(invalid))
    );
    assert_eq!(
        end(&setup, "person", "x").await,
        Err(Refused::Shared(invalid))
    );
}

fn stamps(setup: &Setup) -> usize {
    let paused = setup.decisions.paused();
    let ended = |paused: &&Paused| matches!(paused, Paused::Ended(..));
    paused.iter().filter(ended).count()
}

#[tokio::test]
async fn spec_sessarea_020_the_last_call_ends_the_pause() {
    let setup = open();
    let first = grant(&setup).await;
    let second = grant(&setup).await;
    end(&setup, "person", &first).await.expect("it ends");
    assert_eq!(stamps(&setup), 0);
    end(&setup, "person", &second).await.expect("it ends");
    assert_eq!(stamps(&setup), 1);
    assert!(setup.calls.take_expired_leases().0.is_empty());
}

#[tokio::test]
async fn spec_sessarea_020_a_lost_stamp_is_left_for_the_sweeper() {
    let setup = open();
    let grant_id = grant(&setup).await;
    setup.decisions.loses_the_next_stamp();
    assert_eq!(
        end(&setup, "person", &grant_id).await,
        Err(Refused::UnknownShared(SharedRefusal::Unavailable))
    );
    let (left, _) = setup.calls.take_expired_leases();
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].1.as_str(), "person");
}

#[tokio::test]
async fn spec_sessarea_020_an_end_that_is_not_recorded() {
    let setup = open();
    let grant_id = grant(&setup).await;
    *setup.audit.room_for.lock().unwrap() = Some(0);
    assert_eq!(
        end(&setup, "person", &grant_id).await,
        Err(Refused::Unknown(VoiceEndCallError::AuditUnavailable))
    );
    assert_eq!(stamps(&setup), 1);
}

#[tokio::test]
async fn spec_sessarea_021_the_key_is_kept_and_forgotten() {
    let setup = open();
    assert_eq!(forget(&setup).await, Ok(false));
    assert_eq!(status(&setup).await, Ok(false));
    assert_eq!(
        about(&setup, CHAT).await,
        Err(Refused::Because(VoiceStartCallError::VoiceKeyMissing))
    );
    assert_eq!(
        save(&setup, "has a space").await,
        Err(Refused::Shared(SharedRefusal::InvalidRequest))
    );
    assert_eq!(save(&setup, "sk-2").await, Ok(true));
    assert_eq!(status(&setup).await, Ok(true));
    let events = setup.audit.events();
    assert!(!format!("{events:?}").contains("sk-2"));
}

#[tokio::test]
async fn spec_sessarea_021_locked() {
    let setup = open();
    *setup.secret.refuses.lock().unwrap() = Some(SecretUnavailable::Locked);
    assert_eq!(
        status(&setup).await,
        Err(Refused::Because(VoiceGetStatusError::VaultLocked))
    );
    assert_eq!(
        save(&setup, "sk-2").await,
        Err(Refused::Because(VoiceSetKeyError::VaultLocked))
    );
    assert_eq!(
        forget(&setup).await,
        Err(Refused::Because(VoiceDeleteKeyError::VaultLocked))
    );
    assert_eq!(
        about(&setup, CHAT).await,
        Err(Refused::Because(VoiceStartCallError::VaultLocked))
    );
}

#[tokio::test]
async fn spec_sessarea_021_storage_gone() {
    let setup = open();
    *setup.secret.refuses.lock().unwrap() = Some(SecretUnavailable::Unavailable);
    assert_eq!(
        status(&setup).await,
        Err(Refused::Shared(SharedRefusal::Unavailable))
    );
    assert_eq!(
        save(&setup, "sk-2").await,
        Err(Refused::UnknownShared(SharedRefusal::Unavailable))
    );
    assert_eq!(
        forget(&setup).await,
        Err(Refused::UnknownShared(SharedRefusal::Unavailable))
    );
    assert_eq!(
        about(&setup, CHAT).await,
        Err(Refused::Shared(SharedRefusal::Unavailable))
    );
}

#[tokio::test]
async fn spec_sessarea_021_a_change_not_recorded() {
    let setup = open();
    *setup.audit.room_for.lock().unwrap() = Some(1);
    assert_eq!(
        save(&setup, "sk-2").await,
        Err(Refused::Unknown(VoiceSetKeyError::AuditUnavailable))
    );
    assert_eq!(status(&setup).await, Ok(true));
    *setup.audit.room_for.lock().unwrap() = Some(1);
    assert_eq!(
        forget(&setup).await,
        Err(Refused::Unknown(VoiceDeleteKeyError::AuditUnavailable))
    );
    assert_eq!(status(&setup).await, Ok(false));
}

#[tokio::test]
async fn spec_sessarea_021_a_call_that_may_have_been_made() {
    let setup = open();
    *setup.audit.room_for.lock().unwrap() = Some(1);
    assert_eq!(
        about(&setup, CHAT).await,
        Err(Refused::Unknown(VoiceStartCallError::AuditUnavailable))
    );
    assert_eq!(setup.provider.told.lock().unwrap().len(), 1);
    *setup.audit.room_for.lock().unwrap() = None;
    *setup.provider.refuses.lock().unwrap() = Some(MintFailure::Unreachable);
    assert_eq!(
        about(&setup, CHAT).await,
        Err(Refused::Unknown(VoiceStartCallError::VoiceUnreachable))
    );
}

#[tokio::test]
async fn spec_sessarea_012_no_voice() {
    let mut setup = open();
    setup.area.calls = None;
    assert_eq!(
        status(&setup).await,
        Err(Refused::Shared(SharedRefusal::NotSupported))
    );
    assert_eq!(
        save(&setup, "sk-2").await,
        Err(Refused::Shared(SharedRefusal::NotSupported))
    );
    assert_eq!(
        forget(&setup).await,
        Err(Refused::Shared(SharedRefusal::NotSupported))
    );
    assert_eq!(
        about(&setup, CHAT).await,
        Err(Refused::Shared(SharedRefusal::NotSupported))
    );
    assert_eq!(
        read_file(&setup, NO_GRANT, &ask_id('a')).await,
        Err(Refused::Shared(SharedRefusal::NotSupported))
    );
    assert_eq!(
        renew(&setup, "person", NO_GRANT).await,
        Err(Refused::Shared(SharedRefusal::NotSupported))
    );
    assert_eq!(
        end(&setup, "person", NO_GRANT).await,
        Err(Refused::Shared(SharedRefusal::NotSupported))
    );
}

#[tokio::test]
async fn spec_sessarea_012_voice_without_chats() {
    let mut setup = open();
    let grant_id = grant(&setup).await;
    setup.area.decisions = Arc::new(NoConversations);
    setup.area.pause = Arc::new(NoConversations);
    assert_eq!(
        over_decisions(&setup).await,
        Err(Refused::Shared(SharedRefusal::NotSupported))
    );
    assert_eq!(
        read_file(&setup, &grant_id, &ask_id('a')).await,
        Err(Refused::Shared(SharedRefusal::Unavailable))
    );
    assert_eq!(end(&setup, "person", &grant_id).await, Ok(()));
}
