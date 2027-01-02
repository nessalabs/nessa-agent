pub(super) mod answers;
pub(super) mod approval_mode;
pub(super) mod auto_picks;
pub(super) mod decision_helper;
pub(super) mod decision_log;
pub(super) mod decision_traces;
pub(super) mod project_rules;
pub(super) mod pushes;
pub(super) mod raised_access;
pub(super) mod rule_uses;
pub(super) mod settle;
pub(super) mod voice_reads;

use project_rules::{DecisionHelperHook, RuleChangeNotice};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Notify;

pub(super) struct ReviewingState {
    voice_lease: Option<Arc<dyn crate::application::VoiceLeaseAuthority>>,
    decision_helper_hook: Option<Arc<dyn DecisionHelperHook>>,
    rule_changes: tokio::sync::broadcast::Sender<RuleChangeNotice>,
    auto_pick_wakeup: Notify,
    screening_wakeup: Notify,
    owed_helper_turns_wakeup: Notify,
    auto_pick_failures: std::sync::Mutex<HashMap<String, (u64, u32)>>,
    decision_traces: decision_traces::DecisionTraces,
}

impl ReviewingState {
    pub(super) fn new(
        voice_lease: Option<Arc<dyn crate::application::VoiceLeaseAuthority>>,
        decision_helper_hook: Option<Arc<dyn DecisionHelperHook>>,
    ) -> Self {
        Self {
            voice_lease,
            decision_helper_hook,
            rule_changes: tokio::sync::broadcast::channel(64).0,
            auto_pick_wakeup: Notify::new(),
            screening_wakeup: Notify::new(),
            owed_helper_turns_wakeup: Notify::new(),
            auto_pick_failures: std::sync::Mutex::default(),
            decision_traces: decision_traces::DecisionTraces::default(),
        }
    }
}
