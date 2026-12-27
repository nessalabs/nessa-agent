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
    /// Agent sends waiting to report their thread's finished turn.
    pub(super) thread_reports: thread_reports::ThreadReports,
    project_notices: project_notices::ProjectNotices,
    background_tasks: OnceLock<Arc<background_tasks::BackgroundTasks>>,
    /// One-shot continuations after a provider usage limit.
    scheduled_messages: OnceLock<Arc<dyn scheduled_messages::ScheduledMessageStore>>,
    /// What each credential was issued to, for telling which device sent a
    /// turn. Unbound reads every device as unknown.
    credential_devices: OnceLock<Arc<dyn nessa_auth::application::pairing::CredentialDeviceSource>>,
    /// Where each settled turn's sign-in outcome goes. Unbound reports nothing.
    sign_in_reports: OnceLock<Arc<dyn crate::application::sign_in_reports::AgentSignInReports>>,
    /// Cedar for the gateway usage-limit preference. Unbound refuses the change.
    preference_policy: OnceLock<
        Arc<dyn crate::application::usage_limit_policy::UsageLimitPreferencePolicyEvaluator>,
    >,
    /// Wakes the continuation loop when a row is accepted or the preference changes.
    schedule_wakeup: Arc<Notify>,
    /// Settlement plans that did not commit. The schedule database holds the
    /// same debt when it accepted the write. This map is the copy written
    /// when that write failed, so this process still retries it. A crash
    /// drops it; the next start's catch-up plans every owner.
    reconcile_retry_owed: std::sync::Mutex<HashMap<String, (u32, u64)>>,
    /// A submit or an outcome whose retry row did not commit. Keyed by
    /// execution id. The same backoff as a reconcile debt. A crash drops it;
    /// the submitting row is still due, and the next pass records the retry.
    submit_retry_owed: std::sync::Mutex<HashMap<String, (u32, u64)>>,
    /// Principal command receipts. Composition binds the shared record runtime.
    /// Absent storage refuses command admission rather than skipping the receipt.
    commands: Arc<OnceLock<Arc<dyn CreationStorage>>>,
    /// The share grants a waiting note's author is checked against before a
    /// turn takes it. Composition binds the gateway's table; without one, a
    /// grant's note is never checked and waits, and an owner's is taken.
    note_authors: Arc<OnceLock<Arc<dyn crate::application::ShareGrants>>>,
    /// The host's gate for the notes it marks (`host_notes`).
    note_gate: Arc<OnceLock<Arc<dyn HostNoteGate>>>,
    /// Where a conversation that may have unfinished turns is marked
    /// (`resumption`). Unbound, nothing is marked or resumed.
    unfinished_turns: OnceLock<Arc<dyn crate::application::UnfinishedTurns>>,
    /// The marks as they were read once after this start, into `records`:
    /// by resumption, or by a principal's gate first if it is used sooner
    /// (`resumption::load_unfinished_marks`).
    loaded_marks: tokio::sync::OnceCell<resumption::LoadedMarks>,
    /// How long a failure's retry waits (`resumption`), bound with the marks.
    failure_backoff: OnceLock<resumption::FailureBackoff>,
    /// Woken when a failure retry is scheduled, so the retry loop waits for
    /// the new earliest one.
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
