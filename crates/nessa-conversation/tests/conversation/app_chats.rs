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

fn policy(credentials: &Arc<Credentials>) -> Arc<CedarConversationAccessPolicy> {
    Arc::new(
        CedarConversationAccessPolicy::new()
            .unwrap()
            .with_apps(credentials.clone()),
    )
}

struct AcceptingToolAudit;

impl crate::application::AgentToolAudit for AcceptingToolAudit {
    fn record(
        &self,
        _: crate::application::AgentToolAuditRecord,
    ) -> crate::application::ConversationFuture<'_, ()> {
        Box::pin(async { Ok(()) })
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
            policy(&credentials),
        );
        fixture.service.bind_app_reaches(credentials.clone());
        Self {
            fixture,
            credentials,
        }
    }

    async fn restarted(self) -> Self {
        self.fixture.service.shutdown().await.unwrap();
        let fixture = self.fixture.restarted_under(policy(&self.credentials));
        fixture.service.bind_app_reaches(self.credentials.clone());
        Self {
            fixture,
            credentials: self.credentials,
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
        self.says_as(who, id, turn, SubmissionMode::Queue).await
    }

    async fn says_as(
        &self,
        who: &str,
        id: &ConversationId,
        turn: &str,
        mode: SubmissionMode,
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
                mode,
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

#[test]
fn spec_appchats_002_a_chat_kept_for_a_peer_is_not_there_for_an_app() {
    use crate::application::{
        AccessAction, AccessAsk, AccessDecision, AccessResource, AccessSubject,
        ConversationAccessPolicyEvaluator,
    };
    let credentials = Arc::new(Credentials(Mutex::new(Credential::Live(
        AppCapabilities::new(AppCapability::AllChats, &[]),
    ))));
    let policy = policy(&credentials);
    let person = caller("person", "read").owner();
    let app = caller(APP, "read");
    let kept = nessa_auth::domain::AppNamespace::DEFAULT;
    let signed_in = nessa_auth::domain::AppNamespace::extension("notes").unwrap();
    let allowed = |namespace, action, resource| {
        matches!(
            policy.evaluate(&AccessAsk {
                subject: AccessSubject::Person {
                    organization: &app.organization_id,
                    principal: &app.principal_id,
                    app_namespace: namespace,
                },
                action,
                resource,
                held: None,
                request: Default::default(),
                target: None,
            }),
            AccessDecision::Allow { .. }
        )
    };
    let catalogue = AccessResource::Catalogue {
        owner: &person,
        app_namespace: &kept,
    };
    let chat = AccessResource::Conversation {
        id: None,
        owner: &person,
        app_namespace: &kept,
        deleted: false,
        created_by: None,
        asked_of: None,
        agent: None,
        made_for: None,
        full_access: false,
    };
    for (action, resource) in [(AccessAction::List, catalogue), (AccessAction::Read, chat)] {
        assert!(allowed(&kept, action, resource));
        assert!(!allowed(&signed_in, action, resource));
    }
}

#[tokio::test]
async fn spec_appchats_004_a_full_access_chat_is_not_driven_once_all_chats_is_off() {
    let chats = Chats::with(AppCapability::AllChats);
    let app = PrincipalId::new(APP).unwrap();
    let project = app_project(&chats.fixture, &app).await;
    let full = chats
        .started(APP, Some(&project), ConversationApprovalMode::Full)
        .await
        .unwrap();
    let auto = chats
        .started(APP, Some(&project), ConversationApprovalMode::Auto)
        .await
        .unwrap();
    chats.now(Credential::Live(AppCapabilities::new(
        AppCapability::Send,
        &[],
    )));
    assert!(matches!(
        chats.sends(&full, "say").await,
        Err(ConversationError::NotFound)
    ));
    chats.sends(&auto, "also").await.unwrap();
    for channel in [Some(&project), None] {
        assert!(chats
            .started(APP, channel, ConversationApprovalMode::Full)
            .await
            .is_err());
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_appchats_003_a_question_asked_in_an_apps_turn_is_the_persons_to_answer() {
    use nessa_sdk::domain::agent_execution::questions::{
        AgentQuestion, AnswerOption, AnswerShape, Question,
    };
    let chats = Chats::with(AppCapability::AllChats);
    let id = chats.persons(ConversationApprovalMode::Auto).await;
    let factory = &chats.fixture.source.factory;
    *factory.ask_questions.lock().unwrap() = vec![AgentQuestion::new(
        "Which one?",
        vec![Question::new(
            "one",
            "Which one?",
            None,
            AnswerShape::One,
            vec![AnswerOption::new("a", "A", None).unwrap()],
            None,
            false,
        )
        .unwrap()],
    )
    .unwrap()];
    let (finish, gate) = tokio::sync::oneshot::channel();
    *factory.permission_gate.lock().unwrap() = Some(gate);
    chats.sends(&id, "say").await.unwrap();
    let service = &chats.fixture.service;
    let question = tokio::time::timeout(std::time::Duration::from_secs(5), async {
        loop {
            let view = service
                .read(id.clone(), caller("person", "read"))
                .await
                .unwrap();
            if let Some(entry) = view.questions.first() {
                break entry.question.clone();
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the person sees the question");
    let answers = |who: &str| {
        service.answer_question(
            id.clone(),
            caller(who, "answer"),
            "say".into(),
            "question".into(),
            question.clone(),
            None,
        )
    };
    assert!(answers(APP).await.is_err());
    answers("person").await.unwrap();
    assert_eq!(factory.question_answers.lock().unwrap().len(), 1);
    finish.send(()).unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_appchats_004_a_stop_ends_what_an_app_started_after_all_chats_is_off() {
    use nessa_sdk::application::agent_execution::{
        agents::AgentError,
        providers::{
            CleanupReport, CloseOutcome, ExecutionReport, ObservationFailure,
            ObservationFailureCause, ProviderExecutionReply, ProviderSessionState,
        },
    };
    let backoff = crate::application::FailureBackoff {
        first: std::time::Duration::ZERO,
        most: std::time::Duration::ZERO,
        attempts: 8,
    };
    let chats = Chats::with(AppCapability::AllChats);
    let bind = |chats: &Chats| {
        let service = &chats.fixture.service;
        service.bind_unfinished_turns(chats.fixture.metadata.clone(), backoff);
        service.bind_principal_admission(Arc::new(AppKeeps(10)));
    };
    bind(&chats);
    let id = chats
        .started(APP, None, ConversationApprovalMode::Auto)
        .await
        .unwrap();
    let factory = &chats.fixture.source.factory;
    *factory.execution_reply.lock().unwrap() =
        Some(ProviderExecutionReply::Finished(ExecutionReport::new(
            Some(Err(AgentError::Deadline)),
            None,
            ProviderSessionState::CleanupReported(CleanupReport::confirmed(CloseOutcome {
                forced: false,
            })),
        )));
    *factory.execution_observation_failure.lock().unwrap() = Some(ObservationFailure::new(
        AgentError::Deadline,
        ObservationFailureCause::ExecutionFailed,
    ));
    chats.sends(&id, "work").await.unwrap();
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        while !owes_a_retry(&chats, &id).await {
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the failed turn is owed a retry");
    chats.now(Credential::Live(AppCapabilities::new(
        AppCapability::ReadOthers,
        &[],
    )));
    let chats = chats.restarted().await;
    bind(&chats);
    let stopped = chats
        .fixture
        .service
        .stop_principal(&caller(APP, "stop"))
        .await;
    assert_eq!(stopped.unwrap(), 1);
    assert!(!owes_a_retry(&chats, &id).await);
}

async fn owes_a_retry(chats: &Chats, id: &ConversationId) -> bool {
    crate::application::UnfinishedTurns::marked(chats.fixture.metadata.as_ref())
        .await
        .unwrap()
        .iter()
        .any(|mark| &mark.conversation_id == id && mark.failures > 0)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_appchats_003_a_turn_an_app_steers_no_longer_acts_as_its_owner_alone() {
    let chats = Chats::with(AppCapability::AllChats);
    let service = &chats.fixture.service;
    service.bind_agent_tool_audit(Arc::new(AcceptingToolAudit));
    let factory = &chats.fixture.source.factory;
    factory
        .inject_steers
        .store(true, std::sync::atomic::Ordering::SeqCst);
    factory
        .native_steering
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let (finish, gate) = tokio::sync::oneshot::channel();
    *factory.execution_gate.lock().unwrap() = Some(gate);
    let id = chats.persons_said(ConversationApprovalMode::Auto).await;
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        while factory.executions.lock().unwrap().is_empty() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the person's turn runs");
    let starts_a_thread = |attempt: &'static str| {
        let id = id.clone();
        async move {
            let (_stop, stopped) = tokio::sync::watch::channel(false);
            service
                .admit_agent_tool(
                    id,
                    attempt.into(),
                    "create_thread".into(),
                    Some(new_id()),
                    crate::application::AgentToolRequest {
                        logical: attempt.into(),
                        command: attempt.into(),
                    },
                    stopped,
                )
                .await
        }
    };
    starts_a_thread("before").await.unwrap();
    chats
        .says_as(APP, &id, "steer", SubmissionMode::Steer)
        .await
        .unwrap();
    assert!(matches!(
        starts_a_thread("after").await,
        Err(ConversationError::NotFound)
    ));
    finish.send(()).unwrap();
}

#[tokio::test]
async fn spec_appchats_003_work_in_a_persons_own_chat_is_not_counted_as_the_apps() {
    let chats = Chats::with(AppCapability::AllChats);
    let service = &chats.fixture.service;
    service.bind_principal_admission(Arc::new(AppKeeps(10)));
    let persons = chats.persons(ConversationApprovalMode::Auto).await;
    let own = chats
        .started(APP, None, ConversationApprovalMode::Auto)
        .await
        .unwrap();
    let mut held = Vec::new();
    for (id, turn, busy) in [(&persons, "theirs", 0), (&own, "own", 1)] {
        let (finish, gate) = tokio::sync::oneshot::channel();
        *chats.fixture.source.factory.execution_gate.lock().unwrap() = Some(gate);
        held.push(finish);
        chats.sends(id, turn).await.unwrap();
        tokio::time::timeout(std::time::Duration::from_secs(5), async {
            while chats
                .fixture
                .source
                .factory
                .executions
                .lock()
                .unwrap()
                .len()
                < held.len()
            {
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("the turn runs");
        let activity = service
            .principal_activity(&caller(APP, "activity"))
            .await
            .unwrap();
        assert_eq!((activity.kept, activity.busy), (1, busy));
    }
    for finish in held {
        finish.send(()).unwrap();
    }
}
