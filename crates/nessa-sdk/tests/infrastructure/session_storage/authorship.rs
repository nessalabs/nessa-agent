//! Public save boundaries refuse contradictory provenance before it can be encoded.
use super::{
    fixtures::{input_record, rows},
    opened,
};
use nessa_sdk::{
    application::agent_execution::sessions::{
        InvocationRecord, SessionChange, SessionSaveUnit, SessionStorage, StorageError,
    },
    domain::agent_execution::{
        executions::{AgentSource, ExecutionId, Initiation},
        prompts::MessageSender,
        sessions::SessionId,
    },
    infrastructure::session_storage::RecordStorage,
};
use nessa_types::app_identity::ExtensionAppId;

fn source(conversation: &str, execution: &str) -> AgentSource {
    AgentSource::new(conversation, ExecutionId::new(execution).unwrap()).unwrap()
}

fn origins() -> Vec<(Initiation, MessageSender)> {
    let original = source("8b547a4b-6974-49a4-b878-d13a9c031f16", "source-turn");
    vec![
        (Initiation::owner(), MessageSender::Agent(original.clone())),
        (Initiation::agent(original.clone()), MessageSender::Person),
        (Initiation::agent(original.clone()), MessageSender::Internal),
        (
            Initiation::agent(original.clone()),
            MessageSender::Plugin(ExtensionAppId::new("notes").unwrap()),
        ),
        (
            Initiation::agent(original.clone()),
            MessageSender::Agent(source(
                "8b547a4b-6974-49a4-b878-d13a9c031f17",
                "source-turn",
            )),
        ),
        (
            Initiation::agent(original),
            MessageSender::Agent(source(
                "8b547a4b-6974-49a4-b878-d13a9c031f16",
                "another-turn",
            )),
        ),
    ]
}

fn input(initiation: Initiation, sender: MessageSender) -> InvocationRecord {
    let mut record = input_record("agent-input", 10);
    record.initiation = initiation;
    record.request.user_message = record.request.user_message.sent_by(sender);
    record
}

#[test]
fn public_fold_refuses_disagreeing_agent_origin_before_retaining_input() {
    let id = SessionId::new("origin-fold").unwrap();
    for (initiation, sender) in origins() {
        let (opening, _) = opened(&id);
        let unit = SessionSaveUnit::new(vec![
            opening,
            SessionChange::InputAccepted(Box::new(input(initiation, sender))),
        ])
        .unwrap();
        assert!(matches!(
            SessionSaveUnit::fold(None, &[unit]),
            Err(StorageError::Corrupt(_))
        ));
    }
    let origin = source("8b547a4b-6974-49a4-b878-d13a9c031f16", "source-turn");
    let valid = input(
        Initiation::agent(origin.clone()),
        MessageSender::Agent(origin),
    );
    let (opening, _) = opened(&id);
    let unit = SessionSaveUnit::new(vec![
        opening,
        SessionChange::InputAccepted(Box::new(valid.clone())),
    ])
    .unwrap();
    assert_eq!(
        SessionSaveUnit::fold(None, &[unit]).unwrap().invocations,
        vec![valid]
    );
}

#[tokio::test]
async fn record_save_refuses_disagreeing_agent_origin_before_append_and_preserves_valid_origin() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("records");
    let storage = RecordStorage::new(&root).unwrap();
    storage.initialize().await.unwrap();
    let id = SessionId::new("origin-storage").unwrap();
    let lease = storage.open(id.clone()).await.unwrap();
    let (opening, _) = opened(&id);
    lease
        .save_changes(
            lease.load().await.unwrap().binding().clone(),
            vec![SessionSaveUnit::new(vec![opening]).unwrap()],
        )
        .await
        .unwrap();
    let binding = lease.load().await.unwrap().binding().clone();
    let prior_rows = rows(&root);
    for (initiation, sender) in origins() {
        let unit = SessionSaveUnit::new(vec![SessionChange::InputAccepted(Box::new(input(
            initiation, sender,
        )))])
        .unwrap();
        assert!(matches!(
            lease.save_changes(binding.clone(), vec![unit]).await,
            Err(StorageError::Corrupt(_))
        ));
        assert_eq!(
            rows(&root),
            prior_rows,
            "refused input must not append records"
        );
        let loaded = lease.load().await.unwrap();
        assert_eq!(loaded.binding(), &binding);
        assert!(loaded.snapshot().unwrap().invocations.is_empty());
    }
    let origin = source("8b547a4b-6974-49a4-b878-d13a9c031f16", "source-turn");
    let valid = input(
        Initiation::agent(origin.clone()),
        MessageSender::Agent(origin),
    );
    lease
        .save_changes(
            binding,
            vec![
                SessionSaveUnit::new(vec![SessionChange::InputAccepted(Box::new(valid.clone()))])
                    .unwrap(),
            ],
        )
        .await
        .unwrap();
    drop(lease);
    let lease = storage.open_existing(id).await.unwrap().unwrap();
    let loaded = lease.load().await.unwrap();
    assert_eq!(loaded.snapshot().unwrap().invocations, vec![valid]);
    drop(lease);
    storage.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_appchats_005_record_storage_restores_the_plugin_that_sent_an_input() {
    let directory = tempfile::tempdir().unwrap();
    let storage = RecordStorage::new(directory.path().join("records")).unwrap();
    storage.initialize().await.unwrap();
    let id = SessionId::new("plugin-storage").unwrap();
    let lease = storage.open(id.clone()).await.unwrap();
    let (opening, _) = opened(&id);
    let sent = input(
        Initiation::owner(),
        MessageSender::Plugin(ExtensionAppId::new("notes").unwrap()),
    );
    lease
        .save_changes(
            lease.load().await.unwrap().binding().clone(),
            vec![SessionSaveUnit::new(vec![
                opening,
                SessionChange::InputAccepted(Box::new(sent.clone())),
            ])
            .unwrap()],
        )
        .await
        .unwrap();
    drop(lease);
    let lease = storage.open_existing(id).await.unwrap().unwrap();
    let loaded = lease.load().await.unwrap();
    assert_eq!(loaded.snapshot().unwrap().invocations, vec![sent]);
    drop(lease);
    storage.shutdown().await.unwrap();
}

#[tokio::test]
async fn record_storage_restores_agent_origin_in_a_forks_copied_input() {
    use nessa_sdk::application::agent_execution::{
        permissions::ActionContext,
        sessions::{HandoffId, HandoffKind, HandoffRecord},
    };
    use nessa_sdk::domain::agent_execution::prompts::{CarriedHistory, CarriedTurn};
    let directory = tempfile::tempdir().unwrap();
    let storage = RecordStorage::new(directory.path().join("records")).unwrap();
    storage.initialize().await.unwrap();
    let id = SessionId::new("fork-origin-storage").unwrap();
    let lease = storage.open(id.clone()).await.unwrap();
    let (opening, _) = opened(&id);
    let actor = ActionContext::new("person", "desktop", "fork").unwrap();
    let origin = source("8b547a4b-6974-49a4-b878-d13a9c031f16", "source-turn");
    let handoff = HandoffRecord {
        id: HandoffId::of_request(&actor),
        kind: HandoffKind::Fork {
            side: false,
            root: SessionId::new("original-chat").unwrap(),
            source: SessionId::new("original-chat").unwrap(),
            history: CarriedHistory::new(
                vec![
                    CarriedTurn::new(Some("agent words"), Some("reply"), Some(origin.clone()))
                        .unwrap(),
                ],
                0,
            )
            .unwrap(),
        },
        actor,
        at_ms: 1,
        after_execution: None,
    };
    lease
        .save_changes(
            lease.load().await.unwrap().binding().clone(),
            vec![
                SessionSaveUnit::new(vec![opening, SessionChange::Handoff(handoff.clone())])
                    .unwrap(),
            ],
        )
        .await
        .unwrap();
    drop(lease);
    let lease = storage.open_existing(id).await.unwrap().unwrap();
    let loaded = lease.load().await.unwrap();
    assert_eq!(loaded.snapshot().unwrap().handoffs, vec![handoff]);
    assert_eq!(
        loaded.snapshot().unwrap().carried_history().turns()[0].agent_source(),
        Some(&origin)
    );
    drop(lease);
    storage.shutdown().await.unwrap();
}
