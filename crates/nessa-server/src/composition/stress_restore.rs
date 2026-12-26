//! One accepted restore for the conversation stress check.
//!
//! Each count is two deferred conversations in one oversized session file.
//! The check opens the loaded one while that file is still there, then moves
//! the file aside and sends in the other. The draft of that send stays.

use std::error::Error;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use async_trait::async_trait;
use nessa_data::local::rusqlite::{params, Connection};
use nessa_data::local::Schema;
use nessa_local_storage::{create_directory, open, OpenMode};
use nessa_sdk::executions::{
    ExecutionId, ExecutionOutcome, Initiation, InvocationKind, InvocationStage, QueueMutation,
    SchedulingCause, SubmissionMode,
};
use nessa_sdk::prompts::{PromptText, UserMessage};
use nessa_sdk::session_storage::RecordStorage;
use nessa_sdk::sessions::{ExecutionSessionId, ProviderContext, SessionId};
use nessa_sdk::{
    executions::ExecutionRequest,
    permissions::ActionContext,
    providers::ProviderIdentity,
    sessions::{
        InvocationRecord, InvocationSchedulingEvent, QueueHistoryRecord, SessionChange,
        SessionSaveUnit, SessionStorage, SubmissionAcknowledgement,
    },
};

use crate::composition::backup::capture_namespace;
use nessa_backup::application::{AdmissionFailure, AdmissionLease, ExportClock, MutationAdmission};
use nessa_backup::infrastructure::snapshot::SESSION_EXPORT_LIMIT;
use nessa_backup::infrastructure::{DirectoryPublisher, FileDeletionLog};

const HISTORY: &str = "restored-history";
/// Shown in the transcript. The list preview is [`HISTORY`], so the window
/// check can tell the loaded turn from the row.
const TURN: &str = "restored turn text";

pub struct StressConversation {
    pub id: String,
    pub title: String,
}

pub struct StressRestore {
    pub source: PathBuf,
    pub loaded: Vec<StressConversation>,
    pub missing: Vec<StressConversation>,
}

struct OpenAdmission;

#[async_trait]
impl MutationAdmission for OpenAdmission {
    async fn hold(&self) -> Result<Box<dyn AdmissionLease + Send + Sync>, AdmissionFailure> {
        Ok(Box::new(OpenHold))
    }
}

struct OpenHold;

impl AdmissionLease for OpenHold {
    fn retirement_signaled(&self) -> bool {
        false
    }
}

struct Clock;

impl ExportClock for Clock {
    fn unix_ms(&self) -> u64 {
        8
    }
}

/// Build the source cut, publish its bundle, and return the mac key path.
///
/// `destination` keeps the source file. The caller stages and accepts it.
pub fn build_stress_restore(
    destination: &Path,
    count: u32,
) -> Result<StressRestore, Box<dyn Error>> {
    if count == 0 {
        return Ok(StressRestore {
            source: destination.join("source").join("records.sqlite3"),
            loaded: Vec::new(),
            missing: Vec::new(),
        });
    }
    let source_dir = destination.join("source");
    create_directory(&source_dir)?;
    let source = source_dir.join("records.sqlite3");
    let metadata_dir = destination.join("captured-namespace").join("conversations");
    create_directory(&metadata_dir)?;
    create_directory(&metadata_dir.join("sessions"))?;
    let grants_dir = destination.join("captured-namespace").join("access-grants");
    create_directory(&grants_dir)?;
    let loaded = (0..count).map(|slot| named(1, slot)).collect::<Vec<_>>();
    let missing = (0..count).map(|slot| named(2, slot)).collect::<Vec<_>>();
    write_metadata(
        &metadata_dir.join("metadata.sqlite3"),
        &grants_dir.join("access-grants.sqlite3"),
        &loaded,
        &missing,
    )?;
    write_sessions(
        &metadata_dir.join("sessions").join("records.sqlite3"),
        &loaded,
        &missing,
    )?;
    // The exporter reads this path. Keep a second copy the check can move.
    fs::copy(
        metadata_dir.join("sessions").join("records.sqlite3"),
        &source,
    )?;
    let bundle = destination.join("bundle");
    let inventory = FileDeletionLog::open(destination.join("inventory"))?;
    let publisher = DirectoryPublisher::new(&bundle);
    let namespace = destination.join("captured-namespace");
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime
        .block_on(capture_namespace(
            &namespace,
            &OpenAdmission,
            &inventory,
            &publisher,
            &Clock,
            &inventory.key(),
        ))
        .map_err(|error| format!("{error:?}"))?;
    let key_file = destination.join("mac.key");
    let mut key = open(&key_file, OpenMode::CreateNew)?;
    key.write_all(&inventory.key().0)?;
    fs::remove_dir_all(namespace)?;
    Ok(StressRestore {
        source,
        loaded,
        missing,
    })
}

fn named(kind: u32, slot: u32) -> StressConversation {
    let id = format!("00000000-0000-4000-8000-{kind:04x}{slot:08x}");
    let title = if kind == 1 {
        format!("Restored history {slot}")
    } else {
        format!("Missing source {slot}")
    };
    StressConversation { id, title }
}

fn write_metadata(
    path: &Path,
    grants: &Path,
    loaded: &[StressConversation],
    missing: &[StressConversation],
) -> Result<(), Box<dyn Error>> {
    let schema = Schema::new(include_str!(
        "../../../nessa-conversation-stores/src/infrastructure/schema.sql"
    ))?;
    let connection = nessa_data::local::open(path, &schema)?;
    let grants_schema = Schema::new(include_str!(
        "../../../nessa-conversation-stores/src/infrastructure/store/grants.sql"
    ))?;
    drop(nessa_data::local::open(grants, &grants_schema)?);
    connection
        .execute(
            "INSERT INTO catalogue_owners(organization_id, owner_kind, owner_id, head) VALUES ('restored', 'person', 'restored', 1)",
            [],
        )?;
    // Both start archived. A live list names every unarchived row, and
    // following a row fetches its deferred history. Listed from the start,
    // that fetch would import them before the window opens the one it loads
    // and moves the source the other one needs.
    for conversation in loaded.iter().chain(missing) {
        connection
            .execute(
                "INSERT INTO conversations(
                    id, organization_id, owner_kind, owner_id, creator_surface, creator_id, creation_action,
                    creation_requested_at_ms, agent, model, approval_mode,
                    creation_revision, change_revision, creation_owner_kind, creation_owner_id
                 ) VALUES (?1, 'restored', 'person', 'restored', 'stress', 'restored', 'restore', 1, ?2, ?3, 'ask', 1, 1, 'person', 'restored')",
                params![conversation.id, restored_agent().name, restored_model()],
            )?;
        connection.execute(
            "INSERT INTO summaries(conversation_id, title, preview, updated_at_ms, archived)
                 VALUES (?1, ?2, ?3, 1, 1)",
            params![conversation.id, conversation.title, HISTORY],
        )?;
    }
    Ok(())
}

fn write_sessions(
    path: &Path,
    loaded: &[StressConversation],
    missing: &[StressConversation],
) -> Result<(), Box<dyn Error>> {
    let directory = path.parent().ok_or("session directory is missing")?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async {
        let storage = RecordStorage::new(directory)?;
        storage.initialize().await?;
        for conversation in loaded {
            save(&storage, &conversation.id, finished_turn()?).await?;
        }
        for conversation in missing {
            save(&storage, &conversation.id, Vec::new()).await?;
        }
        storage.shutdown().await?;
        Ok::<(), Box<dyn Error>>(())
    })?;
    // A table the session reader never copies. Its pages make the file
    // larger than an export will inline, so both conversations are deferred,
    // and a fetch copies only the small records above.
    let database = Connection::open(path)?;
    let padding = i64::try_from(SESSION_EXPORT_LIMIT)? + 4096;
    database.execute_batch("CREATE TABLE padding (blob BLOB);")?;
    database.execute(
        "INSERT INTO padding (blob) VALUES (zeroblob(?1))",
        params![padding],
    )?;
    Ok(())
}

async fn save(
    storage: &RecordStorage,
    id: &str,
    turn: Vec<SessionChange>,
) -> Result<(), Box<dyn Error>> {
    let id = SessionId::new(id)?;
    let lease = storage.open(id.clone()).await?;
    let binding = lease.load().await?.binding().clone();
    let mut changes = vec![SessionChange::Opened {
        id,
        provider: ProviderIdentity::new(
            restored_agent().provider_name,
            restored_model(),
            "restored",
        )?,
        context: ProviderContext::Absent,
    }];
    changes.extend(turn);
    let unit = SessionSaveUnit::new(changes)?;
    lease.save_changes(binding, vec![unit]).await?;
    Ok(())
}

fn finished_turn() -> Result<Vec<SessionChange>, Box<dyn Error>> {
    let id = ExecutionId::new("restored-turn")?;
    let actor = ActionContext::new("person", "panel", "restored-turn")?;
    let edge = |before, stage, cause, actor| InvocationSchedulingEvent {
        kind: InvocationKind::Queued,
        target: None,
        before,
        stage,
        cause,
        actor,
        steering_failure: None,
        at_ms: None,
    };
    let moved = |before, stage, cause| SessionChange::SchedulingTransition {
        execution_id: id.clone(),
        event: edge(Some(before), stage, cause, None),
    };
    let decided = |mutation, actor| {
        SessionChange::QueueDecision(QueueHistoryRecord {
            mutation,
            actor,
            scheduling_length: Some(1),
        })
    };
    let input = InvocationRecord {
        decline: None,
        cancellation_delivery: None,
        resumed_from: None,
        target_event_offset: None,
        submission: SubmissionMode::Queued,
        request: ExecutionRequest {
            execution_id: id.clone(),
            user_message: UserMessage::text_only(PromptText::new(TURN)?),
            estimated_input_tokens: 1,
            reserved_output_tokens: 1,
        },
        actor: actor.clone(),
        initiation: Initiation::owner(),
        host_facts: None,
        notes: Vec::new(),
        handoff: None,
        acknowledgement: SubmissionAcknowledgement::Acknowledged,
        events: Vec::new(),
        scheduling: vec![edge(
            None,
            InvocationStage::Queued,
            SchedulingCause::Submitted,
            Some(actor.clone()),
        )],
        provider_report: None,
        local_cancellation: None,
        stop_asked: None,
        local_outcome: None,
        result: None,
    };
    let (admitted, selected) = (id.clone(), id.clone());
    let kind = InvocationKind::Queued;
    Ok(vec![
        SessionChange::ProviderContext {
            before: ProviderContext::Absent,
            after: ProviderContext::recorded_after(ExecutionSessionId::new("restored")?, 0),
        },
        SessionChange::InputAccepted(Box::new(input)),
        decided(QueueMutation::Admitted { id: admitted, kind }, Some(actor)),
        decided(QueueMutation::Selected { id: selected }, None),
        moved(
            InvocationStage::Queued,
            InvocationStage::Running,
            SchedulingCause::Dispatched,
        ),
        SessionChange::LocalSettlement {
            execution_id: id.clone(),
            before: None,
            after: Ok(ExecutionOutcome::Completed),
            local_outcome: Some(ExecutionOutcome::Completed),
        },
        moved(
            InvocationStage::Running,
            InvocationStage::Settled,
            SchedulingCause::ExecutionSettled,
        ),
    ])
}

fn restored_agent() -> &'static nessa_types::agents::AgentDescriptor {
    nessa_types::agents::vendors::descriptors()
        .next()
        .expect("a build compiles at least one agent")
}

/// The model they ran, the restored agent's bundled default.
fn restored_model() -> &'static str {
    restored_agent()
        .launch
        .bundled
        .as_ref()
        .map_or("", |adapter| adapter.default_model)
}
