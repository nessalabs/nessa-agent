use super::session::{follow_refusal, strict_decode};
use crate::read_only_sync::application::GatewayError;
use nessa_contract_desk::shapes::{FollowsChanged, FollowsEnded};
use nessa_contract_sessions::{limits::TRANSCRIPT_STATES, shapes::ConversationViewFollowed};
use nessa_product_values::shapes::ConversationViewCursor;
use nessa_protocol::product::passive_read::{conforming_view_cursor, view_cursor_behind};

pub(super) const VIEW_FOLLOW_ID: &str = "view";

pub(crate) struct FollowedView {
    pub followed: Box<ConversationViewFollowed>,
    pub more: bool,
}

pub(crate) enum ViewDelivery {
    View(FollowedView),
    Again,
    Refused(GatewayError),
}

pub(super) struct ViewFollow {
    conversation: String,
    shown: Option<ConversationViewCursor>,
    waiting: Option<FollowedView>,
    ended: Option<FollowsEnded>,
}

impl ViewFollow {
    pub fn new(conversation: String, shown: Option<ConversationViewCursor>) -> Self {
        Self {
            conversation,
            shown,
            waiting: None,
            ended: None,
        }
    }

    pub fn changed(&mut self, told: FollowsChanged) -> Result<(), GatewayError> {
        let change = told.change.ok_or(GatewayError::Protocol)?;
        if self.ended.is_some() || told.whole != Some(true) {
            return Err(GatewayError::Protocol);
        }
        let followed: Box<ConversationViewFollowed> = strict_decode(change)?;
        let view = &followed.view;
        if view.conversation_id != self.conversation
            || !TRANSCRIPT_STATES.contains(&view.transcript_state.as_str())
            || !conforming_view_cursor(&followed.cursor)
        {
            return Err(GatewayError::Protocol);
        }
        let more = told.more == Some(true);
        if let Some(shown) = &self.shown {
            if more || view_cursor_behind(&followed.cursor, shown) {
                return Ok(());
            }
        }
        if !more {
            self.shown = Some(ConversationViewCursor {
                incarnation: followed.cursor.incarnation.clone(),
                position: followed.cursor.position.clone(),
            });
        }
        self.waiting = Some(FollowedView { followed, more });
        Ok(())
    }

    pub fn ended(&mut self, ended: FollowsEnded) {
        self.ended.get_or_insert(ended);
    }

    pub fn waits(&self) -> bool {
        self.waiting.is_some() || self.ended.is_some()
    }

    pub fn take(&mut self) -> Option<ViewDelivery> {
        if let Some(view) = self.waiting.take() {
            return Some(ViewDelivery::View(view));
        }
        self.ended.take().map(|ended| match ended.refusal {
            Some(refusal) if !ended.again => ViewDelivery::Refused(follow_refusal(refusal.code)),
            _ => ViewDelivery::Again,
        })
    }
}

#[cfg(test)]
#[path = "../../../../tests/read_only_sync/gateway/view_follow.rs"]
mod tests;
