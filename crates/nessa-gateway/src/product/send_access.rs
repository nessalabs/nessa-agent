use std::sync::Arc;

use nessa_agent_ports::agent_execution::executions::AdmissionNotice;
use nessa_session_view::domain::ConversationId;

use super::chat_access::ChatAccess;
use super::turn_timing::TurnTimings;

struct FirstWords {
    timings: Arc<TurnTimings>,
    chat: ConversationId,
    turn: String,
    asked_ms: u64,
}

impl AdmissionNotice for FirstWords {
    fn admitted(&self) {
        self.timings
            .sent(&self.chat.to_string(), &self.turn, self.asked_ms);
    }
}

impl ChatAccess {
    pub fn asked_now(&self, chat: &ConversationId, turn: &str) -> Arc<dyn AdmissionNotice> {
        let state = self.state();
        Arc::new(FirstWords {
            timings: state.local_timings.clone(),
            chat: chat.clone(),
            turn: turn.to_owned(),
            asked_ms: state.clock.unix_milliseconds(),
        })
    }
}
