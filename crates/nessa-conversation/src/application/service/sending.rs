pub(super) mod ask_again;
pub(super) mod background_tasks;
mod continuation_prompt;
pub(super) mod drive_turns;
pub(super) mod host_notes;
mod message_room;
pub(super) mod mutation;
pub(super) mod named_file_nudge;
pub(super) mod notes;
pub(super) mod person_words;
pub(super) mod plans;
pub(super) mod posts;
pub(super) mod project_notices;
pub(super) mod resumption;
pub(super) mod running;
mod saved_checks;
pub(super) mod scheduled_messages;
pub(super) mod settled_turns;
pub(super) mod sign_in;
mod submission_fingerprint;
pub(super) mod submission_settlement;
pub(super) mod submit;
pub(super) mod telling;
pub(super) mod thread_report_admission;
pub(super) mod thread_reports;
pub(super) mod turn_origins;
pub(super) mod turn_outcomes;
pub(super) mod turn_standing;

use super::wiring::{BackgroundTasksWiring, UnfinishedTurnsWiring};
use crate::application::ConversationTurnOriginAudit;
use host_notes::HostNoteGate;
use nessa_agent_ports::agent_execution::commands::CreationStorage;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Notify;

pub(super) struct SendingState {
    turn_origin_audit: Arc<dyn ConversationTurnOriginAudit>,
    pub(super) thread_reports: thread_reports::ThreadReports,
    project_notices: project_notices::ProjectNotices,
    background_tasks: Option<Arc<background_tasks::BackgroundTasks>>,
    scheduled_messages: Option<Arc<dyn scheduled_messages::ScheduledMessageStore>>,
    credential_devices:
        Option<Arc<dyn nessa_auth_pairing::application::pairing::CredentialDeviceSource>>,
    sign_in_reports: Option<Arc<dyn crate::application::sign_in_reports::AgentSignInReports>>,
    preference_policy: Option<
        Arc<dyn crate::application::usage_limit_policy::UsageLimitPreferencePolicyEvaluator>,
    >,
    schedule_wakeup: Arc<Notify>,
    reconcile_retry_owed: std::sync::Mutex<HashMap<String, (u32, u64)>>,
    reconcile_rescan_owed: std::sync::atomic::AtomicBool,
    submit_retry_owed: std::sync::Mutex<HashMap<String, (u32, u64)>>,
    commands: Option<Arc<dyn CreationStorage>>,
    note_authors: Option<Arc<dyn crate::application::ShareGrants>>,
    note_gate: Option<Arc<dyn HostNoteGate>>,
    unfinished_turns: Option<Arc<dyn crate::application::UnfinishedTurns>>,
    loaded_marks: tokio::sync::OnceCell<resumption::LoadedMarks>,
    failure_backoff: Option<resumption::FailureBackoff>,
    retry_scheduled: tokio::sync::Notify,
    named_file_nudges: Option<Arc<dyn crate::application::NamedFileNudgeAudit>>,
    cards: super::CardsWiring,
}

impl SendingState {
    pub(in crate::application::service) fn share_grants(
        &self,
    ) -> Option<&Arc<dyn crate::application::ShareGrants>> {
        self.note_authors.as_ref()
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn new(
        turn_origin_audit: Arc<dyn ConversationTurnOriginAudit>,
        thread_reports: Option<Arc<dyn thread_reports::ThreadReportStore>>,
        project_notices: Option<Arc<dyn project_notices::ProjectNoticeStore>>,
        background_tasks: Option<BackgroundTasksWiring>,
        scheduled_messages: Option<Arc<dyn scheduled_messages::ScheduledMessageStore>>,
        credential_devices: Option<
            Arc<dyn nessa_auth_pairing::application::pairing::CredentialDeviceSource>,
        >,
        sign_in_reports: Option<Arc<dyn crate::application::sign_in_reports::AgentSignInReports>>,
        preference_policy: Option<
            Arc<dyn crate::application::usage_limit_policy::UsageLimitPreferencePolicyEvaluator>,
        >,
        commands: Option<Arc<dyn CreationStorage>>,
        note_authors: Option<Arc<dyn crate::application::ShareGrants>>,
        note_gate: Option<Arc<dyn HostNoteGate>>,
        unfinished_turns: Option<UnfinishedTurnsWiring>,
        named_file_nudges: Option<Arc<dyn crate::application::NamedFileNudgeAudit>>,
        cards: super::CardsWiring,
    ) -> Self {
        let (unfinished_turns, failure_backoff) = match unfinished_turns {
            Some(wiring) => (Some(wiring.marks), Some(wiring.backoff)),
            None => (None, None),
        };
        Self {
            turn_origin_audit,
            thread_reports: thread_reports::ThreadReports::new(thread_reports),
            project_notices: project_notices::ProjectNotices::new(project_notices),
            background_tasks: background_tasks.map(background_tasks::BackgroundTasks::from_wiring),
            scheduled_messages,
            credential_devices,
            sign_in_reports,
            preference_policy,
            schedule_wakeup: Arc::new(Notify::new()),
            reconcile_retry_owed: std::sync::Mutex::default(),
            reconcile_rescan_owed: std::sync::atomic::AtomicBool::new(false),
            submit_retry_owed: std::sync::Mutex::default(),
            commands,
            note_authors,
            note_gate,
            unfinished_turns,
            loaded_marks: tokio::sync::OnceCell::new(),
            failure_backoff,
            retry_scheduled: tokio::sync::Notify::new(),
            named_file_nudges,
            cards,
        }
    }

    pub(super) fn remember_reconcile_retry(
        &self,
        conversation: &str,
        failures: u32,
        retry_at_ms: u64,
        limit: usize,
    ) {
        let mut map = self
            .reconcile_retry_owed
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut evicted = false;
        if !map.contains_key(conversation) && map.len() >= limit {
            if let Some(oldest) = map
                .iter()
                .min_by_key(|(_, (_, retry_at))| *retry_at)
                .map(|(key, _)| key.clone())
            {
                map.remove(&oldest);
                evicted = true;
            }
        }
        map.insert(conversation.to_owned(), (failures, retry_at_ms));
        drop(map);
        if evicted {
            self.reconcile_rescan_owed
                .store(true, std::sync::atomic::Ordering::Release);
            self.schedule_wakeup.notify_one();
        }
    }

    pub(super) fn take_reconcile_rescan_owed(&self) -> bool {
        self.reconcile_rescan_owed
            .swap(false, std::sync::atomic::Ordering::AcqRel)
    }
}
pub(super) mod view_timers;
pub(super) mod views;
