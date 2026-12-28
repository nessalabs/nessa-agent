pub(super) mod background_tasks;
pub(super) mod drive_turns;
pub(super) mod host_notes;
pub(super) mod mutation;
pub(super) mod named_file_nudge;
pub(super) mod notes;
pub(super) mod person_words;
pub(super) mod plans;
pub(super) mod posts;
pub(super) mod project_notices;
pub(super) mod resumption;
pub(super) mod running;
pub(super) mod scheduled_messages;
pub(super) mod settled_turns;
pub(super) mod sign_in;
pub(super) mod submission_settlement;
pub(super) mod submit;
pub(super) mod telling;
pub(super) mod thread_report_admission;
pub(super) mod thread_reports;
pub(super) mod turn_origins;
pub(super) mod turn_outcomes;
pub(super) mod turn_standing;

use crate::application::ConversationTurnOriginAudit;
use host_notes::HostNoteGate;
use nessa_agent_ports::agent_execution::commands::CreationStorage;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};
use tokio::sync::Notify;

pub(super) struct SendingState {
    turn_origin_audit: Arc<dyn ConversationTurnOriginAudit>,
    pub(super) thread_reports: thread_reports::ThreadReports,
    project_notices: project_notices::ProjectNotices,
    background_tasks: OnceLock<Arc<background_tasks::BackgroundTasks>>,
    scheduled_messages: OnceLock<Arc<dyn scheduled_messages::ScheduledMessageStore>>,
    credential_devices:
        OnceLock<Arc<dyn nessa_auth_pairing::application::pairing::CredentialDeviceSource>>,
    sign_in_reports: OnceLock<Arc<dyn crate::application::sign_in_reports::AgentSignInReports>>,
    preference_policy: OnceLock<
        Arc<dyn crate::application::usage_limit_policy::UsageLimitPreferencePolicyEvaluator>,
    >,
    schedule_wakeup: Arc<Notify>,
    reconcile_retry_owed: std::sync::Mutex<HashMap<String, (u32, u64)>>,
    submit_retry_owed: std::sync::Mutex<HashMap<String, (u32, u64)>>,
    commands: Arc<OnceLock<Arc<dyn CreationStorage>>>,
    note_authors: Arc<OnceLock<Arc<dyn crate::application::ShareGrants>>>,
    note_gate: Arc<OnceLock<Arc<dyn HostNoteGate>>>,
    unfinished_turns: OnceLock<Arc<dyn crate::application::UnfinishedTurns>>,
    loaded_marks: tokio::sync::OnceCell<resumption::LoadedMarks>,
    failure_backoff: OnceLock<resumption::FailureBackoff>,
    retry_scheduled: tokio::sync::Notify,
    named_file_nudges: OnceLock<Arc<dyn crate::application::NamedFileNudgeAudit>>,
}

impl SendingState {
    pub(super) fn new(turn_origin_audit: Arc<dyn ConversationTurnOriginAudit>) -> Self {
        Self {
            turn_origin_audit,
            thread_reports: Default::default(),
            project_notices: Default::default(),
            background_tasks: OnceLock::new(),
            scheduled_messages: OnceLock::new(),
            credential_devices: OnceLock::new(),
            sign_in_reports: OnceLock::new(),
            preference_policy: OnceLock::new(),
            schedule_wakeup: Arc::new(Notify::new()),
            reconcile_retry_owed: std::sync::Mutex::default(),
            submit_retry_owed: std::sync::Mutex::default(),
            commands: Arc::new(OnceLock::new()),
            note_authors: Arc::new(OnceLock::new()),
            note_gate: Arc::new(OnceLock::new()),
            unfinished_turns: OnceLock::new(),
            loaded_marks: tokio::sync::OnceCell::new(),
            failure_backoff: OnceLock::new(),
            retry_scheduled: tokio::sync::Notify::new(),
            named_file_nudges: OnceLock::new(),
        }
    }
}
