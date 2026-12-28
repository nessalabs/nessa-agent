use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth::application::session::ReadCurrentSession;
use nessa_auth::{
    application::ports::AccessReader, application::ports::AccessSnapshot, application::ports::Clock,
};
use nessa_auth::{domain::MembershipRole, domain::Resource};
use nessa_conversation::application::{
    ConversationCaller, ConversationError, ConversationService, PreferenceUpdate,
    UsageLimitPreferenceFacts, UsageLimitPreferenceGrant,
};
use nessa_gateway_desk::{AutoContinue, NotSet};
use nessa_gateway_frame::Caller;

pub(super) struct ChatsAutoContinue {
    pub(super) chats: Option<Arc<ConversationService>>,
    pub(super) access: Arc<dyn AccessReader>,
    pub(super) clock: Arc<dyn Clock>,
    pub(super) gateway: Resource,
}

#[async_trait]
impl AutoContinue for ChatsAutoContinue {
    async fn set(&self, caller: &Caller, request_id: &str, on: bool) -> Result<bool, NotSet> {
        let chats = self.chats.as_ref().ok_or(NotSet::NoChatsHere)?;
        let now = ReadCurrentSession {
            access: self.access.as_ref(),
            clock: self.clock.as_ref(),
        }
        .execute(caller.session())
        .await
        .map_err(|error| match error.is_momentary() {
            true => NotSet::NobodyAnswered,
            false => NotSet::NotAllowed,
        })?;
        let asks = ConversationCaller::signed_in(caller.session(), request_id.to_owned());
        let set = chats
            .set_usage_limit_auto_continue(on, asks, facts(&now, &self.gateway))
            .await;
        kept(set)
    }
}

fn kept(set: Result<PreferenceUpdate, ConversationError>) -> Result<bool, NotSet> {
    match set {
        Ok(PreferenceUpdate::Stored(on)) => Ok(on),
        Ok(PreferenceUpdate::Refused { .. }) => Err(NotSet::NotAllowed),
        Err(ConversationError::InvalidInput) => Err(NotSet::Unreadable),
        Err(ConversationError::RequestConflict) => Err(NotSet::RequestReused),
        Ok(PreferenceUpdate::Pending) | Err(_) => Err(NotSet::Unsure),
    }
}

fn facts(now: &AccessSnapshot, gateway: &Resource) -> UsageLimitPreferenceFacts {
    let role = match now.membership.role() {
        MembershipRole::Admin => "admin",
        MembershipRole::Member => "member",
    };
    let grants = now.credential.grants().iter().map(|grant| {
        let on = grant.resource();
        UsageLimitPreferenceGrant {
            action: grant.action().as_str().to_owned(),
            resource_id: on.id().as_str().to_owned(),
            organization_id: on.organization_id().as_str().to_owned(),
        }
    });
    UsageLimitPreferenceFacts {
        principal_id: now.credential.principal_id().as_str().to_owned(),
        organization_id: now.membership.organization_id().as_str().to_owned(),
        role: role.to_owned(),
        active: now.membership.is_active(),
        grants: grants.collect(),
        gateway_id: gateway.id().as_str().to_owned(),
        gateway_organization: gateway.organization_id().as_str().to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_refusal_before_the_write_is_certain() {
        let refused = PreferenceUpdate::Refused { policies: vec![] };
        for (set, answer) in [
            (Ok(PreferenceUpdate::Stored(true)), Ok(true)),
            (Ok(PreferenceUpdate::Stored(false)), Ok(false)),
            (Ok(refused), Err(NotSet::NotAllowed)),
            (Ok(PreferenceUpdate::Pending), Err(NotSet::Unsure)),
            (
                Err(ConversationError::InvalidInput),
                Err(NotSet::Unreadable),
            ),
            (
                Err(ConversationError::RequestConflict),
                Err(NotSet::RequestReused),
            ),
            (Err(ConversationError::Unavailable), Err(NotSet::Unsure)),
        ] {
            assert_eq!(kept(set), answer);
        }
    }
}
