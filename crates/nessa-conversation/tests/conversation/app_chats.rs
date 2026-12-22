use super::*;
use crate::infrastructure::CedarConversationAccessPolicy;
use nessa_auth::application::{
    app_credential::{AppCapabilities, AppCapability, AppReach, AppReaches},
    ports::AccessError,
};
use nessa_sdk::application::agent_execution::commands::MutationFailure;
use nessa_types::app_identity::ExtensionAppId;

const APP: &str = "app:person:notes";

enum Credential {
    Live(AppCapabilities),
    Gone,
    Unreadable,
}

struct Credentials(Mutex<Credential>);

impl AppReaches for Credentials {
    fn reach(
        &self,
        _: &OrganizationId,
        principal: &PrincipalId,
        _: u64,
    ) -> Result<Option<AppReach>, AccessError> {
        if principal.as_str() != APP {
            return Ok(None);
        }
        match &*self.0.lock().unwrap() {
            Credential::Live(capabilities) => Ok(Some(AppReach {
                app: ExtensionAppId::new("notes").unwrap(),
                acts_for: PrincipalId::new("person").unwrap(),
                capabilities: capabilities.clone(),
            })),
            Credential::Gone => Ok(None),
            Credential::Unreadable => Err(AccessError::Unavailable),
        }
    }
}

struct Chats {
    fixture: Fixture,
    credentials: Arc<Credentials>,
}

impl Chats {
    fn with(allowed: AppCapability) -> Self {
        let credentials = Arc::new(Credentials(Mutex::new(Credential::Live(
            AppCapabilities::new(allowed, &[]),
        ))));
        let fixture = Fixture::built_with(
            crate::conversation_test_support::claude_erasers(),
            None,
            |_| crate::infrastructure::in_process_environment().into(),
            Arc::new(
                CedarConversationAccessPolicy::new()
                    .unwrap()
                    .with_apps(credentials.clone()),
            ),
        );
        fixture.service.bind_app_reaches(credentials.clone());
        Self {
            fixture,
            credentials,
        }
    }

    fn now(&self, credential: Credential) {
        *self.credentials.0.lock().unwrap() = credential;
    }

    async fn started(
        &self,
        who: &str,
        channel: Option<&Channel>,
        mode: ConversationApprovalMode,
    ) -> Result<ConversationId, ConversationError> {
        let id = new_id();
        self.fixture
            .service
            .create(
                id.clone(),
                caller(who, "create"),
                RequestedConversation {
                    channel: channel.map(|channel| channel.id().clone()),
                    approval_mode: Some(mode),
                    ..RequestedConversation::default()
                },
            )
            .await
            .map(|_| id)
    }

    async fn persons(&self, mode: ConversationApprovalMode) -> ConversationId {
        self.started("person", None, mode).await.unwrap()
    }

    async fn sends(&self, id: &ConversationId, turn: &str) -> Result<(), ConversationError> {
        self.says(APP, id, turn).await
    }

    async fn says(
        &self,
        who: &str,
        id: &ConversationId,
        turn: &str,
    ) -> Result<(), ConversationError> {
        self.fixture
            .service
            .submit_command(
                self.fixture.service.commands().unwrap(),
                id.clone(),
                caller(who, turn),
                nessa_sdk::domain::agent_execution::executions::Initiation::owner(),
                who == "person",
                turn.to_owned(),
                SubmittedMessage {
                    uploads: Vec::new(),
                    text: "hello".into(),
                    ..SubmittedMessage::default()
                },
                SubmissionMode::Queue,
            )
            .await
            .map(|_| ())
            .map_err(|failure| match failure {
                MutationFailure::Target(error) => error,
                _ => ConversationError::Unavailable,
            })
    }

    async fn persons_said(&self, mode: ConversationApprovalMode) -> ConversationId {
        let id = self.persons(mode).await;
        self.says("person", &id, "mine").await.unwrap();
        id
    }

    async fn forks(&self, source: &ConversationId) -> Option<ConversationId> {
        let fork = new_id();
        self.fixture
            .service
            .fork(
                self.fixture.service.commands().unwrap(),
                fork.clone(),
                caller(APP, "fork"),
                source.clone(),
            )
            .await
            .ok()
            .map(|_| fork)
    }

    async fn stops(&self, id: &ConversationId, turn: &str) -> bool {
        self.fixture
            .service
            .stop_command(
                self.fixture.service.commands().unwrap(),
                id.clone(),
                caller(APP, "stop"),
                turn.into(),
            )
            .await
            .is_ok()
    }

    async fn reads(&self, id: &ConversationId) -> bool {
        self.fixture
            .service
            .read(id.clone(), caller(APP, "read"))
            .await
            .is_ok()
    }

    async fn listed(&self) -> Vec<String> {
        self.fixture
            .service
            .list(caller(APP, "list"), false)
            .await
            .unwrap()
            .conversations
            .into_iter()
            .map(|entry| entry.conversation_id)
            .collect()
    }

    async fn record(&self, id: &ConversationId) -> crate::domain::Conversation {
        crate::application::ConversationRepository::load(self.fixture.metadata.as_ref(), id)
            .await
            .unwrap()
            .unwrap()
    }
}

#[tokio::test]
async fn spec_appchats_002_an_app_that_reads_others_lists_and_reads_its_persons_chats() {
    for allowed in [AppCapability::ReadOthers, AppCapability::AllChats] {
        let chats = Chats::with(allowed);
        let id = chats.persons_said(ConversationApprovalMode::Auto).await;
        assert_eq!(chats.listed().await, [id.to_string()]);
        assert!(chats.reads(&id).await);
    }
}

#[tokio::test]
async fn spec_appchats_002_an_app_without_either_permission_reaches_only_its_own() {
    let chats = Chats::with(AppCapability::Read);
    let persons = chats.persons(ConversationApprovalMode::Auto).await;
    let own = chats
        .started(APP, None, ConversationApprovalMode::Auto)
        .await
        .unwrap();
    chats.sends(&own, "say").await.unwrap();
    assert_eq!(chats.listed().await, [own.to_string()]);
    assert!(!chats.reads(&persons).await);
    assert!(matches!(
        chats.sends(&persons, "other").await,
        Err(ConversationError::NotFound)
    ));
}

#[tokio::test]
async fn spec_appchats_002_another_persons_chat_is_not_there_for_an_app() {
    let chats = Chats::with(AppCapability::AllChats);
    let others = chats
        .started("someone", None, ConversationApprovalMode::Auto)
        .await
        .unwrap();
    assert!(chats.listed().await.is_empty());
    assert!(!chats.reads(&others).await);
    assert!(matches!(
        chats.sends(&others, "say").await,
        Err(ConversationError::NotFound)
    ));
    assert!(chats.forks(&others).await.is_none());
}

#[tokio::test]
async fn spec_appchats_002_a_deleted_chat_is_refused_to_an_app() {
    for allowed in [AppCapability::ReadOthers, AppCapability::AllChats] {
        let chats = Chats::with(allowed);
        let id = chats.persons_said(ConversationApprovalMode::Auto).await;
        chats
            .fixture
            .service
            .delete(id.clone(), caller("person", "delete"))
            .await
            .unwrap();
        assert!(chats.listed().await.is_empty());
        assert!(!chats.reads(&id).await);
        assert!(chats.sends(&id, "say").await.is_err());
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_appchats_003_an_app_with_all_chats_sends_to_and_stops_a_persons_chat() {
    for mode in [
        ConversationApprovalMode::Ask,
        ConversationApprovalMode::Full,
    ] {
        let chats = Chats::with(AppCapability::AllChats);
        let id = chats.persons(mode).await;
        chats.sends(&id, "say").await.unwrap();
        assert!(chats.stops(&id, "say").await, "{mode:?}");
        assert_eq!(chats.record(&id).await.approval_mode(), mode);
    }
}

#[tokio::test]
async fn spec_appchats_003_an_app_with_all_chats_starts_the_persons_own_chats() {
    let chats = Chats::with(AppCapability::AllChats);
    let project = chats.fixture.channel("project", None).await;
    for channel in [Some(&project), None] {
        for mode in [
            ConversationApprovalMode::Auto,
            ConversationApprovalMode::Full,
        ] {
            let id = chats.started(APP, channel, mode).await.unwrap();
            let record = chats.record(&id).await;
            assert_eq!(record.approval_mode(), mode);
            assert_eq!(record.owner(), &caller("person", "read").owner());
            assert_eq!(record.creation().creator().as_str(), APP);
            chats
                .fixture
                .service
                .read(id, caller("person", "read"))
                .await
                .unwrap();
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_appchats_003_a_fork_an_app_makes_keeps_the_sources_access_and_owner() {
    let chats = Chats::with(AppCapability::AllChats);
    let source = chats.persons(ConversationApprovalMode::Full).await;
    chats.sends(&source, "say").await.unwrap();
    assert!(chats.stops(&source, "say").await);
    let fork = chats.forks(&source).await.unwrap();
    let record = chats.record(&fork).await;
    let view = chats
        .fixture
        .service
        .read(fork, caller("person", "read"))
        .await
        .unwrap();
    assert_eq!(view.handoffs[0].turns[0].plugin.as_deref(), Some("notes"));
    assert_eq!(record.approval_mode(), ConversationApprovalMode::Full);
    assert_eq!(record.owner(), &caller("person", "read").owner());
    assert_eq!(record.creation().creator().as_str(), APP);
}

#[tokio::test]
async fn spec_appchats_003_an_app_that_only_reads_others_changes_no_chat() {
    let chats = Chats::with(AppCapability::ReadOthers);
    let project = chats.fixture.channel("project", None).await;
    let id = chats.persons_said(ConversationApprovalMode::Auto).await;
    assert!(matches!(
        chats.sends(&id, "say").await,
        Err(ConversationError::NotFound)
    ));
    assert!(!chats.stops(&id, "say").await);
    assert!(chats.forks(&id).await.is_none());
    assert!(matches!(
        chats
            .started(APP, Some(&project), ConversationApprovalMode::Auto)
            .await,
        Err(ConversationError::ChannelNotFound)
    ));
    assert_eq!(chats.listed().await, [id.to_string()]);
}

#[tokio::test]
async fn spec_appchats_003_an_app_with_all_chats_cannot_delete_a_persons_chat() {
    let chats = Chats::with(AppCapability::AllChats);
    let id = chats.persons(ConversationApprovalMode::Ask).await;
    let service = &chats.fixture.service;
    assert!(service
        .delete(id.clone(), caller(APP, "delete"))
        .await
        .is_err());
    assert!(chats.reads(&id).await);
}

#[tokio::test]
async fn spec_appchats_004_access_ends_as_soon_as_the_credential_does() {
    let chats = Chats::with(AppCapability::AllChats);
    let id = chats.persons(ConversationApprovalMode::Auto).await;
    let started = chats
        .started(APP, None, ConversationApprovalMode::Auto)
        .await
        .unwrap();
    assert!(chats.reads(&id).await);
    for credential in [
        Credential::Live(AppCapabilities::new(AppCapability::Read, &[])),
        Credential::Gone,
    ] {
        chats.now(credential);
        for chat in [&id, &started] {
            assert!(!chats.reads(chat).await);
            assert!(chats.sends(chat, "say").await.is_err());
        }
        assert!(chats.listed().await.is_empty());
    }
}

#[tokio::test]
async fn spec_appchats_004_an_unreadable_credential_refuses_rather_than_admits() {
    let chats = Chats::with(AppCapability::AllChats);
    let id = chats.persons(ConversationApprovalMode::Auto).await;
    chats.now(Credential::Unreadable);
    assert!(!chats.reads(&id).await);
    assert!(chats.sends(&id, "say").await.is_err());
    assert!(chats
        .started(APP, None, ConversationApprovalMode::Auto)
        .await
        .is_err());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_appchats_005_an_apps_message_is_kept_as_the_apps_and_never_the_persons() {
    let chats = Chats::with(AppCapability::AllChats);
    let id = chats.persons(ConversationApprovalMode::Auto).await;
    chats.sends(&id, "say").await.unwrap();
    let view = chats
        .fixture
        .service
        .read(id.clone(), caller("person", "read"))
        .await
        .unwrap();
    let shown: Vec<_> = view
        .messages
        .iter()
        .map(|message| (message.user_text.as_str(), message.plugin.as_deref()))
        .collect();
    assert_eq!(shown, [("hello", Some("notes"))]);
    let records = chats.fixture.origins.records.lock().unwrap();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].conversation_id, id);
    assert_eq!(records[0].initiator_principal_id.as_str(), APP);
    assert_eq!(
        records[0].origin,
        Some(crate::application::TurnOrigin::Plugin {
            app: "notes".into()
        })
    );
}

#[tokio::test]
async fn spec_appchats_003_chats_an_app_starts_for_its_person_count_toward_its_limit() {
    let chats = Chats::with(AppCapability::AllChats);
    chats
        .fixture
        .service
        .bind_principal_admission(Arc::new(AppKeeps(1)));
    chats.persons(ConversationApprovalMode::Auto).await;
    chats
        .started(APP, None, ConversationApprovalMode::Auto)
        .await
        .unwrap();
    assert!(matches!(
        chats
            .started(APP, None, ConversationApprovalMode::Auto)
            .await,
        Err(ConversationError::PrincipalLimitReached)
    ));
}

#[test]
fn spec_appchats_003_an_apps_message_never_settles_a_question_asked_of_the_person() {
    use crate::application::{service::settle::settlement_of, TurnOrigin};
    let plugin = TurnOrigin::Plugin {
        app: "notes".into(),
    };
    for expected in [None, Some("a1")] {
        for (spoken, returns) in [(false, false), (true, false), (false, true)] {
            assert_eq!(
                settlement_of(Some(&plugin), expected, spoken, returns),
                None
            );
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_appchats_005_a_stop_an_app_asks_for_names_the_app() {
    let chats = Chats::with(AppCapability::AllChats);
    let id = chats.persons_said(ConversationApprovalMode::Auto).await;
    assert!(chats.stops(&id, "mine").await);
    let service = &chats.fixture.service;
    let kept = service
        .lookup_command(
            service.commands().unwrap(),
            id.clone(),
            caller(APP, "stop"),
            crate::application::service::mutation::stop_lookup_binding(
                &id,
                &caller(APP, "stop"),
                "mine",
            )
            .unwrap(),
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(kept.binding().actor().principal_id(), APP);
}
