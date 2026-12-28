use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use nessa_agent_domain::agent_execution::questions::{
    AgentQuestion, AnswerOption, AnswerShape, Question,
};
use nessa_auth_ports::domain::{OrganizationId, PrincipalId};
use nessa_conversation::application::{
    ConversationCaller, ConversationDependencies, ConversationLimits, ConversationService,
    ConversationWiring, RequestedConversation, SubmissionMode, SubmittedMessage,
};
use nessa_conversation_stores::conversation_test_support::{
    access_policy, claude_erasers, in_process_environment, mode_agents,
    runtime_message_commit_clock, AcceptingCreationAudit, AcceptingDeletionAudit, InMemoryStorage,
    MemoryRepository, MemorySummaries, ProviderFactory, RecordingFileLinkAudit, RecordingModeAudit,
    RecordingModeExecutionAudit, RecordingTurnOriginAudit, TestClock, Unlisted, DELETION_BUDGETS,
};
use nessa_gateway_sessions::contract_tests::{
    answering_contract, sending_contract, AnsweringHarness, SendingHarness,
};
use nessa_gateway_sessions::stand_ins::{KeptAnswers, KeptSending};
use nessa_gateway_sessions::{
    Asked, NewChats, Notes, Questions, Reviews, ServiceAnswers, ServiceSending, Turns,
};
use nessa_session_store::RecordStorage;
use nessa_session_view::domain::ConversationId;
use nessa_session_view::view::ConversationView;
use tempfile::TempDir;
use tokio::sync::oneshot;

fn person(principal: &str, request_id: &str) -> ConversationCaller {
    ConversationCaller {
        organization_id: OrganizationId::new("org").unwrap(),
        principal_id: PrincipalId::new(principal).unwrap(),
        surface_id: "panel".to_owned(),
        action_id: request_id.to_owned(),
        person: None,
    }
}

fn new_id() -> ConversationId {
    ConversationId::new(&uuid::Uuid::new_v4().to_string()).unwrap()
}

const WHOLE: usize = 32_768;

fn asked(text: &[u8], id: &str, key: String) -> Asked {
    let told: serde_json::Value = serde_json::from_slice(text).unwrap();
    let of = |field: &str| told[field].as_str().unwrap().to_owned();
    Asked {
        turn: of("turnId"),
        id: of(id),
        key,
    }
}

struct Real {
    service: ConversationService,
    provider: Arc<ProviderFactory>,
    sending: ServiceSending,
    answers: ServiceAnswers,
    _commands: TempDir,
}

impl Real {
    fn new() -> Self {
        let commands = tempfile::tempdir().unwrap();
        let storage = RecordStorage::new(commands.path().join("records")).unwrap();
        let provider = Arc::new(ProviderFactory::default());
        let repository = Arc::new(MemoryRepository::default());
        let execution_audit = Arc::new(RecordingModeExecutionAudit::default());
        let mode_audit = Arc::new(RecordingModeAudit::default());
        let service = ConversationService::with_wiring(
            ConversationDependencies {
                input_files: None,
                access_policy: access_policy(),
                agents: mode_agents(provider.clone(), execution_audit),
                storage: Arc::new(InMemoryStorage::new()),
                metadata: repository,
                mode_audit,
                creation_audit: Arc::new(AcceptingCreationAudit),
                file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
                turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
                deletion_audit: Arc::new(AcceptingDeletionAudit),
                attachments: None,
                summaries: Arc::new(MemorySummaries::default()),
                listing: Arc::new(Unlisted),
                provider_sessions: claude_erasers(),
                deletion_budgets: DELETION_BUDGETS,
                message_commit_clock: runtime_message_commit_clock(),
                clock: Arc::new(TestClock),
                environment: in_process_environment(),
            },
            ConversationLimits::default(),
            None,
            ConversationWiring {
                commands: Some(Arc::new(storage)),
                ..Default::default()
            },
        )
        .unwrap();
        provider.answer_succeeds.store(true, Ordering::SeqCst);
        Self {
            sending: ServiceSending(service.clone()),
            answers: ServiceAnswers(service.clone()),
            service,
            provider,
            _commands: commands,
        }
    }

    fn hold(&self) {
        let (release, gate) = oneshot::channel();
        *self.provider.permission_gate.lock().unwrap() = Some(gate);
        std::mem::forget(release);
    }

    async fn waiting(
        &self,
        owner: &ConversationCaller,
        chat: &ConversationId,
        key: impl Fn(&ConversationView) -> Option<String>,
    ) -> String {
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let view = self.service.read(chat.clone(), owner.clone()).await;
                if let Some(key) = key(&view.unwrap()) {
                    break key;
                }
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap()
    }

    async fn turn(&self, owner: &ConversationCaller) -> ConversationId {
        let chat = new_id();
        self.service
            .create(
                chat.clone(),
                owner.clone(),
                RequestedConversation::default(),
            )
            .await
            .unwrap();
        let message = SubmittedMessage {
            text: "ask me".to_owned(),
            ..SubmittedMessage::default()
        };
        let by = person(owner.principal_id.as_str(), "submit");
        self.service
            .submit(
                chat.clone(),
                by,
                "turn".to_owned(),
                message,
                SubmissionMode::Queue,
            )
            .await
            .unwrap();
        chat
    }
}

#[async_trait]
impl SendingHarness for Real {
    fn person(&self, principal: &str, request_id: &str) -> ConversationCaller {
        person(principal, request_id)
    }

    fn new_id(&self) -> ConversationId {
        new_id()
    }

    fn chats(&self) -> &dyn NewChats {
        &self.sending
    }

    fn turns(&self) -> &dyn Turns {
        &self.sending
    }

    fn notes(&self) -> &dyn Notes {
        &self.sending
    }

    async fn settled(&self, owner: &ConversationCaller, chat: &ConversationId) {
        tokio::time::timeout(Duration::from_secs(5), async {
            let running = || self.service.active_execution(chat.clone(), owner.clone());
            while running().await.unwrap().is_some() {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
    }
}

#[async_trait]
impl AnsweringHarness for Real {
    fn person(&self, principal: &str, request_id: &str) -> ConversationCaller {
        person(principal, request_id)
    }

    fn reviews(&self) -> &dyn Reviews {
        &self.answers
    }

    fn questions(&self) -> &dyn Questions {
        &self.answers
    }

    async fn review(&self, owner: &ConversationCaller) -> (ConversationId, Asked) {
        self.provider.request_permission.store(1, Ordering::SeqCst);
        self.hold();
        let chat = self.turn(owner).await;
        let key = self
            .waiting(owner, &chat, |view| {
                view.permissions.first().map(|asked| asked.review.clone())
            })
            .await;
        self.provider.request_permission.store(0, Ordering::SeqCst);
        let (chat_id, by) = (chat.clone(), owner.clone());
        let (text, _) = self
            .service
            .permission_review(chat_id, by, key.clone(), 0, WHOLE)
            .await
            .unwrap();
        (chat, asked(&text, "permissionId", key))
    }

    async fn question(&self, owner: &ConversationCaller) -> (ConversationId, Asked) {
        let which = AnswerOption::new("a", "A", None).unwrap();
        let one = AnswerShape::One;
        let question = Question::new("one", "Which?", None, one, vec![which], None, false);
        let question = AgentQuestion::new("Which?", vec![question.unwrap()]).unwrap();
        *self.provider.ask_questions.lock().unwrap() = vec![question];
        self.hold();
        let chat = self.turn(owner).await;
        let key = self
            .waiting(owner, &chat, |view| {
                view.questions.first().map(|asked| asked.question.clone())
            })
            .await;
        let (chat_id, by) = (chat.clone(), owner.clone());
        let (text, _) = self
            .service
            .question_review(chat_id, by, key.clone(), 0, WHOLE)
            .await
            .unwrap();
        (chat, asked(&text, "questionId", key))
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn spec_sessarea_080_contract_on_the_service() {
    sending_contract(&Real::new()).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn spec_sessarea_085_contract_on_the_service() {
    answering_contract(&Real::new()).await;
}

#[derive(Default)]
struct Fake {
    sending: KeptSending,
    answers: KeptAnswers,
}

#[async_trait]
impl SendingHarness for Fake {
    fn person(&self, principal: &str, request_id: &str) -> ConversationCaller {
        person(principal, request_id)
    }

    fn new_id(&self) -> ConversationId {
        new_id()
    }

    fn chats(&self) -> &dyn NewChats {
        &self.sending
    }

    fn turns(&self) -> &dyn Turns {
        &self.sending
    }

    fn notes(&self) -> &dyn Notes {
        &self.sending
    }

    async fn settled(&self, _: &ConversationCaller, _: &ConversationId) {}
}

#[async_trait]
impl AnsweringHarness for Fake {
    fn person(&self, principal: &str, request_id: &str) -> ConversationCaller {
        person(principal, request_id)
    }

    fn reviews(&self) -> &dyn Reviews {
        &self.answers
    }

    fn questions(&self) -> &dyn Questions {
        &self.answers
    }

    async fn review(&self, owner: &ConversationCaller) -> (ConversationId, Asked) {
        let asked = Asked {
            turn: "turn".to_owned(),
            id: "asks".to_owned(),
            key: "a".repeat(32),
        };
        let chat = new_id();
        let owner = owner.principal_id.as_str();
        self.answers
            .ask(owner, chat.clone(), asked.clone(), b"may it run?");
        (chat, asked)
    }

    async fn question(&self, owner: &ConversationCaller) -> (ConversationId, Asked) {
        self.review(owner).await
    }
}

#[tokio::test]
async fn spec_sessarea_080_contract_on_the_stand_in() {
    sending_contract(&Fake::default()).await;
}

#[tokio::test]
async fn spec_sessarea_085_contract_on_the_stand_in() {
    answering_contract(&Fake::default()).await;
}
