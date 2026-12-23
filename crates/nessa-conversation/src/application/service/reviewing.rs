pub(super) mod answers;
pub(super) mod approval_mode;
pub(super) mod auto_picks;
pub(super) mod decision_helper;
pub(super) mod decision_log;
pub(super) mod decision_traces;
pub(super) mod project_rules;
pub(super) mod raised_access;
pub(super) mod settle;
pub(super) mod voice_reads;

use project_rules::{DecisionHelperHook, RuleChangeNotice};
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};
use tokio::sync::Notify;

pub(super) struct ReviewingState {
    voice_lease: OnceLock<Arc<dyn crate::application::VoiceLeaseAuthority>>,
    decision_helper_hook: OnceLock<Arc<dyn DecisionHelperHook>>,
    rule_changes: tokio::sync::broadcast::Sender<RuleChangeNotice>,
    /// Wakes auto-pick when an ask is kept, paused or resumed, or an owner's
    /// decision settings change (`auto_picks.rs`).
    auto_pick_wakeup: Notify,
    screening_wakeup: Notify,
    owed_helper_turns_wakeup: Notify,
    /// Asks auto-pick could not send, with when to try again and how many
    /// tries failed: kept here only, so a restart tries each at once.
    auto_pick_failures: std::sync::Mutex<HashMap<String, (u64, u32)>>,
    /// One open `decision` span per waiting ask (`decision_traces.rs`).
    decision_traces: decision_traces::DecisionTraces,
}

impl ReviewingState {
    pub(super) fn new() -> Self {
        Self {
            voice_lease: OnceLock::new(),
            decision_helper_hook: OnceLock::new(),
            rule_changes: tokio::sync::broadcast::channel(64).0,
            auto_pick_wakeup: Notify::new(),
            screening_wakeup: Notify::new(),
            owed_helper_turns_wakeup: Notify::new(),
            auto_pick_failures: std::sync::Mutex::default(),
            decision_traces: decision_traces::DecisionTraces::default(),
        }
    }
}
