use super::*;
use crate::{
    application::{background_tasks::BackgroundSource, ConversationCaller},
    domain::{BackgroundCommand, TaskCause, TaskDelivery, TaskLifecycle, TaskOutcome, TaskStop},
};
use nessa_auth_ports::domain::{OrganizationId, PrincipalId};
fn actor() -> TaskInitiator {
    TaskInitiator::new("person".into(), "panel".into(), "delete".into()).unwrap()
}
fn record(id: &str) -> BackgroundRecord {
    BackgroundRecord {
        id: BackgroundTaskId::new(id).unwrap(),
        command: BackgroundCommand::new("echo payload", 120).unwrap(),
        source: BackgroundSource {
            conversation: ConversationId::new("00000000-0000-0000-0000-000000001201").unwrap(),
            execution: "original-turn".into(),
            tool_call: format!("native-{id}"),
            caller: ConversationCaller {
                organization_id: OrganizationId::new("org").unwrap(),
                principal_id: PrincipalId::new("person").unwrap(),
                surface_id: "panel".into(),
                action_id: "start".into(),
                person: None,
            },
            workspace: "/tmp".into(),
        },
        lifecycle: TaskLifecycle::admitted(100),
    }
}
fn outcome() -> TaskOutcome {
    TaskOutcome {
        cause: TaskCause::Exited,
        ran_in: crate::domain::TaskPlace::Local,
        scope: Some(1),
        process: Some(2),
        os_pid: Some(3),
        exit_code: Some(0),
        signal: None,
        cleanup_verified: true,
        stdout: "PRIVATE_OUTPUT".into(),
        stderr: String::new(),
        omitted_bytes: 7,
        output_complete: true,
        error: None,
    }
}
#[tokio::test]
async fn background_store_commits_audit_with_current_state_and_preserves_first_binding() {
    let directory = tempfile::tempdir().unwrap();
    nessa_local_storage::create_directory(&directory.path().join("data")).unwrap();
    let path = directory.path().join("data/tasks.sqlite3");
    let store = LocalBackgroundTasks::open(&path).unwrap();
    let first = record("build");
    store.save(first.clone(), None).await.unwrap();
    store.save(first.clone(), None).await.unwrap();
    let stopped = BackgroundRecord {
        lifecycle: first
            .lifecycle
            .request_stop(TaskStop::ConversationDeleted(actor()))
            .unwrap(),
        ..first.clone()
    };
    store.save(stopped.clone(), Some(0)).await.unwrap();
    let terminal = BackgroundRecord {
        lifecycle: stopped.lifecycle.settle(outcome(), 200).unwrap(),
        ..stopped.clone()
    };
    let mut stolen = terminal.clone();
    stolen.source.tool_call = "retry-row".into();
    assert_eq!(
        store.save(stolen, Some(1)).await,
        Err(BackgroundTaskError::Conflict)
    );
    store.save(terminal.clone(), Some(1)).await.unwrap();
    let delivered = BackgroundRecord {
        lifecycle: terminal
            .lifecycle
            .finish_delivery(TaskDelivery::Delivered)
            .unwrap(),
        ..terminal.clone()
    };
    store.save(delivered.clone(), Some(2)).await.unwrap();
    drop(store);
    let reopened = LocalBackgroundTasks::open(&path).unwrap();
    assert_eq!(
        reopened
            .read(&first.source.conversation, &first.id)
            .await
            .unwrap(),
        Some(delivered.clone())
    );
    assert!(reopened.pending().await.unwrap().is_empty());
    let audit: Vec<String> = reopened
        .connection
        .lock()
        .unwrap()
        .prepare("SELECT evidence FROM transitions ORDER BY revision")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert_eq!(audit.len(), 4);
    assert!(audit.iter().all(|s| !s.contains("PRIVATE_OUTPUT")));
    let settled: serde_json::Value = serde_json::from_str(&audit[2]).unwrap();
    assert_eq!(settled["process"]["scope"], 1);
    assert_eq!(settled["process"]["process"], 2);
    assert_eq!(settled["process"]["exitCode"], 0);
    assert!(audit[1].contains("conversation_deleted") && audit[1].contains("delete"));
    reopened
        .forget_conversation(&first.source.conversation, actor())
        .await
        .unwrap();
    assert!(reopened
        .read(&first.source.conversation, &first.id)
        .await
        .unwrap()
        .is_none());
    let retained_admission: String = reopened
        .connection
        .lock()
        .unwrap()
        .query_row(
            "SELECT evidence FROM transitions WHERE revision = 0",
            [],
            |row| row.get(0),
        )
        .unwrap();
    let admitted: serde_json::Value = serde_json::from_str(&retained_admission).unwrap();
    assert_eq!(
        admitted["admission"],
        serde_json::json!({
            "command":"echo payload", "timeoutSeconds":120, "workspace":"/tmp", "execution":"original-turn",
            "toolCall":"native-build", "organization":"org", "principal":"person", "surface":"panel", "action":"start"
        })
    );
    assert_eq!(
        reopened
            .connection
            .lock()
            .unwrap()
            .query_row("SELECT COUNT(*) FROM transitions", [], |row| row
                .get::<_, i64>(0))
            .unwrap(),
        5
    );
}
#[tokio::test]
async fn background_store_capacity_and_failed_audit_never_partially_admit() {
    let directory = tempfile::tempdir().unwrap();
    nessa_local_storage::create_directory(&directory.path().join("data")).unwrap();
    let store = LocalBackgroundTasks::open(&directory.path().join("data/tasks.sqlite3")).unwrap();
    for index in 0..MAX_CONVERSATION_BACKGROUND_TASKS {
        store
            .save(record(&format!("task-{index}")), None)
            .await
            .unwrap();
    }
    assert_eq!(
        store.save(record("overflow"), None).await,
        Err(BackgroundTaskError::Capacity)
    );
    let first = record("task-0");
    assert_eq!(
        store
            .forget_conversation(&first.source.conversation, actor())
            .await,
        Err(BackgroundTaskError::CleanupUnverified)
    );
    store.connection.lock().unwrap().execute_batch("CREATE TRIGGER refuse_audit BEFORE INSERT ON transitions BEGIN SELECT RAISE(ABORT, 'injected audit failure'); END;").unwrap();
    let next = BackgroundRecord {
        lifecycle: first
            .lifecycle
            .request_stop(TaskStop::GatewayStopped(actor()))
            .unwrap(),
        ..first.clone()
    };
    assert_eq!(
        store.save(next, Some(0)).await,
        Err(BackgroundTaskError::Storage)
    );
    assert_eq!(
        store
            .read(&first.source.conversation, &first.id)
            .await
            .unwrap(),
        Some(first)
    );
}

#[tokio::test]
async fn spec_storerec_001_an_entry_that_disagrees_with_its_index_is_kept_and_not_resumed() {
    for field in [
        "conversation",
        "task",
        "execution",
        "tool_call",
        "revision",
        "command",
        "retained",
    ] {
        let directory = tempfile::tempdir().unwrap();
        nessa_local_storage::create_directory(&directory.path().join("data")).unwrap();
        let path = directory.path().join("data/tasks.sqlite3");
        let store = LocalBackgroundTasks::open(&path).unwrap();
        let first = record("first");
        store.save(first.clone(), None).await.unwrap();
        {
            let connection = store.connection.lock().unwrap();
            if field == "retained" {
                connection
                    .execute("UPDATE tasks SET retained = 0", [])
                    .unwrap();
            } else {
                let mut forged: serde_json::Value =
                    serde_json::from_str(&encoding::encode(&first).unwrap()).unwrap();
                forged[field] = match field {
                    "conversation" => serde_json::json!("00000000-0000-0000-0000-000000001202"),
                    "revision" => serde_json::json!(1),
                    _ => serde_json::json!("other"),
                };
                connection
                    .execute("UPDATE tasks SET record = ?1", [forged.to_string()])
                    .unwrap();
            }
        }
        assert_eq!(
            store.read(&first.source.conversation, &first.id).await,
            Err(BackgroundTaskError::Storage),
            "{field}"
        );
        assert_eq!(
            store
                .for_calls(
                    &first.source.conversation,
                    vec![(
                        first.source.execution.clone(),
                        first.source.tool_call.clone()
                    )]
                )
                .await,
            Ok(BackgroundCalls {
                records: vec![],
                unreadable: vec![(
                    first.source.execution.clone(),
                    first.source.tool_call.clone()
                )],
            }),
            "{field}"
        );
        let before = stored(&store);
        drop(store);
        let store = LocalBackgroundTasks::open(&path).unwrap();
        assert_eq!(store.pending().await, Ok(vec![]), "{field}");
        assert_eq!(stored(&store), before, "{field}");
    }
}

fn stored(store: &LocalBackgroundTasks) -> Vec<(String, i64, Vec<u8>)> {
    store
        .connection
        .lock()
        .unwrap()
        .prepare("SELECT task, retained, CAST(record AS BLOB) FROM tasks ORDER BY task")
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

async fn finished(store: &LocalBackgroundTasks, id: &str) -> BackgroundRecord {
    let first = record(id);
    store.save(first.clone(), None).await.unwrap();
    let ended = BackgroundRecord {
        lifecycle: first.lifecycle.settle(outcome(), 200).unwrap(),
        ..first
    };
    store.save(ended.clone(), Some(0)).await.unwrap();
    let done = BackgroundRecord {
        lifecycle: ended
            .lifecycle
            .finish_delivery(TaskDelivery::Delivered)
            .unwrap(),
        ..ended
    };
    store.save(done.clone(), Some(1)).await.unwrap();
    done
}

const DAMAGE: [&str; 3] = [
    "UPDATE tasks SET record = json_insert(record, '$.added_later', 1) WHERE task = 'old'",
    "UPDATE tasks SET record = CAST(x'7bff' AS TEXT) WHERE task = 'old'",
    "DELETE FROM transitions WHERE task = 'old' AND revision = 0",
];

#[tokio::test]
async fn spec_storerec_001_one_unreadable_entry_keeps_neither_the_store_nor_the_others_shut() {
    for damage in DAMAGE {
        let directory = tempfile::tempdir().unwrap();
        nessa_local_storage::create_directory(&directory.path().join("data")).unwrap();
        let path = directory.path().join("data/tasks.sqlite3");
        let store = LocalBackgroundTasks::open(&path).unwrap();
        let good = finished(&store, "good").await;
        let old = finished(&store, "old").await;
        let running = record("running");
        store.save(running.clone(), None).await.unwrap();
        store
            .connection
            .lock()
            .unwrap()
            .execute_batch(damage)
            .unwrap();
        let before = stored(&store);
        drop(store);

        let store = LocalBackgroundTasks::open(&path).unwrap();
        assert_eq!(store.pending().await, Ok(vec![running]), "{damage}");
        assert_eq!(
            store.read(&good.source.conversation, &good.id).await,
            Ok(Some(good.clone())),
            "{damage}"
        );
        assert_eq!(
            store.read(&old.source.conversation, &old.id).await,
            Err(BackgroundTaskError::Storage),
            "{damage}"
        );
        assert_eq!(
            store.save(record("old"), None).await,
            Err(BackgroundTaskError::Storage),
            "{damage}"
        );
        assert_eq!(stored(&store), before, "{damage}");
        finished(&store, "new").await;
    }
}

#[tokio::test]
async fn spec_storerec_001_an_unreadable_entry_keeps_its_place_and_goes_only_with_its_chat() {
    let directory = tempfile::tempdir().unwrap();
    nessa_local_storage::create_directory(&directory.path().join("data")).unwrap();
    let store = LocalBackgroundTasks::open(&directory.path().join("data/tasks.sqlite3")).unwrap();
    for index in 0..MAX_CONVERSATION_BACKGROUND_TASKS {
        store
            .save(record(&format!("task-{index}")), None)
            .await
            .unwrap();
    }
    let sql = |text: &str| {
        store
            .connection
            .lock()
            .unwrap()
            .execute_batch(text)
            .unwrap()
    };
    sql("UPDATE tasks SET record = '{}'");
    assert_eq!(
        store.save(record("overflow"), None).await,
        Err(BackgroundTaskError::Capacity)
    );
    let chat = record("task-0").source.conversation;
    assert_eq!(
        store.forget_conversation(&chat, actor()).await,
        Err(BackgroundTaskError::CleanupUnverified)
    );
    assert_eq!(stored(&store).len(), MAX_CONVERSATION_BACKGROUND_TASKS);
    sql("UPDATE tasks SET retained = 0");
    store.forget_conversation(&chat, actor()).await.unwrap();
    assert!(stored(&store).is_empty());
    let evidence: Vec<String> = store
        .connection
        .lock()
        .unwrap()
        .prepare("SELECT evidence FROM transitions WHERE revision = 1")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert_eq!(evidence.len(), MAX_CONVERSATION_BACKGROUND_TASKS);
    for line in evidence {
        let line: serde_json::Value = serde_json::from_str(&line).unwrap();
        assert_eq!(
            line,
            serde_json::json!({
                "operation": "conversation_deleted", "before": "unreadable", "after": "erased",
                "initiator": {"principal": "person", "surface": "panel", "action": "delete"},
            })
        );
    }
}
