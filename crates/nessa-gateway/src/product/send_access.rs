use std::sync::Arc;

use nessa_agent_ports::agent_execution::executions::AdmissionNotice;
use nessa_gateway_frame::Caller;
use nessa_session_view::domain::{ConversationApprovalMode, ConversationId};

use super::chat_access::ChatAccess;
use super::owner_phone;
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
    pub async fn may_start_in(
        &self,
        caller: &Caller,
        asked: Option<ConversationApprovalMode>,
        otherwise: ConversationApprovalMode,
    ) -> Result<(), &'static str> {
        let asked = asked.map(ConversationApprovalMode::as_str);
        owner_phone::admit_creation(self.state(), caller.session(), asked, otherwise.as_str()).await
    }

    pub async fn may_link_files(&self, caller: &Caller, files: usize) -> Result<(), &'static str> {
        owner_phone::admit_submission_input(self.state(), caller.session(), files).await
    }

    pub async fn may_remember(&self, caller: &Caller) -> Result<(), &'static str> {
        owner_phone::admit_remember(self.state(), caller.session()).await
    }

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
