use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use nessa_artifacts::application::ChatArtifacts;
use nessa_auth_ports::domain::{OrganizationId, Owner, PrincipalId};
use nessa_conversation::application::{
    ConversationCaller, ConversationLimits, ConversationService,
};
use nessa_conversation::domain::{Conversation, Creation};
use nessa_conversation_stores::conversation_test_support::{MemoryRepository, MemorySummaries};
use nessa_gateway_sessions::contract_tests::{upkeep_contract, Listed, UpkeepHarness};
use nessa_gateway_sessions::stand_ins::{Chat, KeptUpkeep};
use nessa_gateway_sessions::{ChatUpkeep, Failed, Opened, ServiceUpkeep};
use nessa_product_values::shapes::SessionErrorCode;
use nessa_product_values::Applied;
use nessa_session_view::domain::{
    ConversationApprovalMode, ConversationId, ConversationModelId, ConversationSummary,
    ConversationTitle,
};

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

struct Real {
    service: ConversationService,
    upkeep: ServiceUpkeep,
    repository: Arc<MemoryRepository>,
    summaries: Arc<MemorySummaries>,
}

impl Real {
    fn new() -> Self {
        let (service, repository, summaries) =
            nessa_conversation_stores::conversation_test_support::fixture_with_summaries_and_wiring(
                ConversationLimits::default(),
                nessa_conversation::application::ConversationWiring {
                    chat_parts: Some(nessa_conversation::application::ChatPartsWiring::disabled()),
                    ..Default::default()
                },
            );
        Self {
            upkeep: ServiceUpkeep(service.clone()),
            service,
            repository,
            summaries,
        }
    }
}

#[async_trait]
impl UpkeepHarness for Real {
    fn person(&self, principal: &str, request_id: &str) -> ConversationCaller {
        person(principal, request_id)
    }

    fn upkeep(&self) -> &dyn ChatUpkeep {
        &self.upkeep
    }

    fn put(&self, owner: &ConversationCaller, said: bool) -> ConversationId {
        let id = new_id();
        let made = Creation::new(
            Owner::person(owner.organization_id.clone(), owner.principal_id.clone()),
            owner.principal_id.clone(),
            "panel".to_owned(),
            "create".to_owned(),
            1,
        )
        .unwrap();
        let chat = Conversation::new(
            id.clone(),
            made,
            nessa_types::agents::AgentId::CLAUDE,
            ConversationModelId::new("test-model").unwrap(),
            ConversationApprovalMode::Ask,
        );
        self.repository
            .records
            .lock()
            .unwrap()
            .insert(id.clone(), chat);
        if said {
            self.summaries.summaries.lock().unwrap().insert(
                id.clone(),
                ConversationSummary::after_message(None, "Hello", None, 1),
            );
        }
        id
    }

    async fn listed(&self, owner: &ConversationCaller, chat: &ConversationId) -> Option<Listed> {
        let id = chat.to_string();
        for archived in [false, true] {
            let list = self.service.list(owner.clone(), archived).await.unwrap();
            if let Some(entry) = list
                .conversations
                .into_iter()
                .find(|entry| entry.conversation_id == id)
            {
                assert_eq!(entry.archived, archived);
                return Some(Listed {
                    title: entry.title,
                    archived,
                });
            }
        }
        None
    }
}

#[derive(Default)]
struct Fake(KeptUpkeep);

#[async_trait]
impl UpkeepHarness for Fake {
    fn person(&self, principal: &str, request_id: &str) -> ConversationCaller {
        person(principal, request_id)
    }

    fn upkeep(&self) -> &dyn ChatUpkeep {
        &self.0
    }

    fn put(&self, owner: &ConversationCaller, said: bool) -> ConversationId {
        let id = new_id();
        self.0.put(id.clone(), Chat::of(owner, said));
        id
    }

    async fn listed(&self, owner: &ConversationCaller, chat: &ConversationId) -> Option<Listed> {
        self.0
            .chat(chat)
            .filter(|kept| kept.owner == owner.principal_id.as_str())
            .filter(|kept| kept.said && kept.deleted.is_none())
            .map(|kept| Listed {
                title: kept.title.map(|title| title.as_str().to_owned()),
                archived: kept.archived,
            })
    }
}

#[tokio::test]
async fn spec_sessarea_004_contract_on_the_stand_in() {
    upkeep_contract(&Fake::default()).await;
}

#[tokio::test]
async fn spec_sessarea_004_contract_on_the_service() {
    upkeep_contract(&Real::new()).await;
}

#[tokio::test]
async fn spec_sessarea_003_write_fails_or_breaks() {
    let real = Real::new();
    let owner = person("person", "lost");
    let chat = real.put(&owner, true);
    let opened = || Opened {
        chat: chat.clone(),
        acting: owner.clone(),
    };
    let lost = |code| {
        Err(Failed {
            code,
            applied: Applied::Unknown,
        })
    };
    let title = ConversationTitle::new("Lost").unwrap();

    real.summaries.record_fails.store(true, Ordering::SeqCst);
    let unwritten = lost(SessionErrorCode::Unavailable);
    assert_eq!(real.upkeep.rename(opened(), title).await, unwritten);
    assert_eq!(real.upkeep.archive(opened(), true).await, unwritten);

    real.summaries.record_panics.store(true, Ordering::SeqCst);
    assert_eq!(
        real.upkeep.archive(opened(), true).await,
        lost(SessionErrorCode::Busy)
    );
}

#[tokio::test]
async fn spec_sessarea_003_deletion_unfinished() {
    let real = Real::new();
    let owner = person("person", "unfinished");
    let chat = real.put(&owner, true);
    real.summaries.erase_fails.store(true, Ordering::SeqCst);

    let failed = real
        .upkeep
        .delete(
            Opened {
                chat: chat.clone(),
                acting: owner.clone(),
            },
            ChatArtifacts::Keep,
        )
        .await
        .unwrap_err();

    assert_eq!(failed.applied, Applied::Unknown);
    assert_eq!(real.listed(&owner, &chat).await, None);
}

#[tokio::test]
async fn spec_sessarea_003_deletion_write_fails() {
    let real = Real::new();
    let owner = person("person", "unanswered");
    let chat = real.put(&owner, true);
    real.repository
        .tombstone_answer_lost
        .store(true, Ordering::SeqCst);

    let failed = real
        .upkeep
        .delete(
            Opened {
                chat: chat.clone(),
                acting: owner.clone(),
            },
            ChatArtifacts::Keep,
        )
        .await;

    assert_eq!(
        failed,
        Err(Failed {
            code: SessionErrorCode::Unavailable,
            applied: Applied::Unknown,
        })
    );
    assert_eq!(real.listed(&owner, &chat).await, None);
}

#[derive(Clone, Default)]
struct Lines(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Lines {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn keep_lines_of_every_thread() {
    let _ = tracing::subscriber::set_global_default(tracing_subscriber::registry());
}

#[tokio::test]
async fn spec_sessarea_013_causes_are_logged() {
    keep_lines_of_every_thread();
    let lines = Lines::default();
    let writer = lines.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .finish();
    let _here = tracing::subscriber::set_default(subscriber);
    let real = Real::new();
    let chat = Opened {
        chat: new_id(),
        acting: person("person", "rename"),
    };
    let title = ConversationTitle::new("Named").unwrap();
    assert!(real.upkeep.rename(chat, title).await.is_err());
    let written = String::from_utf8(lines.0.lock().unwrap().clone()).unwrap();
    assert!(
        written.contains("method=\"sessions.rename\" code=\"session_not_found\" causes=not-found"),
        "{written}"
    );
}
