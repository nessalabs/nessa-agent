use nessa_auth::application::session::AuthenticatedSession;
use nessa_gateway_frame::{AdmittedAs, Caller};
use nessa_product_values::shapes::ConversationErrorCode;
use nessa_session_view::domain::ConversationId;

use super::chat_access::ChatAccess;
use super::read_access::{admit_command_target, admit_conversation};
use super::state::ProductRouteState;
use crate::conversation::application::{
    load_conversation, AccessAction, AccessAsk, AccessDecision, AccessDenial, AccessResource,
    AccessSubject, RequestShape,
};

impl ChatAccess {
    pub async fn may_read(
        &self,
        caller: &Caller,
        chat: &ConversationId,
    ) -> Result<(), &'static str> {
        as_owner(caller)?;
        admit_conversation(self.state(), caller.session(), chat)
            .await
            .map(|_| ())
    }

    pub async fn may_upload(
        &self,
        caller: &Caller,
        chat: &ConversationId,
    ) -> Result<(), &'static str> {
        admit_command_target(self.state(), caller.session(), chat, AccessAction::Act).await
    }

    pub async fn may_call_about(
        &self,
        caller: &Caller,
        chat: &ConversationId,
    ) -> Result<(), &'static str> {
        let (state, session) = (self.state(), caller.session());
        self.may_read(caller, chat).await?;
        admit_command_target(state, session, chat, AccessAction::Act).await?;
        let Some((_, conversations, _)) = state.reads.passive_read.as_ref() else {
            return Err(ConversationErrorCode::ConversationsNotConfigured.as_str());
        };
        let kept = load_conversation(conversations.as_ref(), chat)
            .await
            .map_err(|_| "temporarily_unavailable")?;
        match kept {
            Some(_) => Ok(()),
            None => admit_start(state, session).await,
        }
    }
}

pub(super) fn as_owner(caller: &Caller) -> Result<(), &'static str> {
    match caller.admitted_as() {
        AdmittedAs::Owner => Ok(()),
        AdmittedAs::Grant { .. }
        | AdmittedAs::Share { .. }
        | AdmittedAs::Visitor { .. }
        | AdmittedAs::App { .. } => Err("forbidden"),
    }
}

async fn admit_start(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
) -> Result<(), &'static str> {
    if super::owner_phone::admit_method(state, session, "conversation.create")
        .await?
        .is_some()
    {
        return Ok(());
    }
    let policy = state
        .reads
        .conversation_access
        .as_deref()
        .ok_or("temporarily_unavailable")?;
    let context = session.context();
    let binding = super::read_access::paired_binding(state, session).await?;
    let (subject, organization, owner) = match &binding {
        Some(binding) => (
            AccessSubject::PairedReader {
                organization: &binding.organization_id,
                signed_in_as: context.principal_id(),
                binding_owner: &binding.owner_id,
                receiver: &binding.receiver_id,
            },
            &binding.organization_id,
            &binding.owner_id,
        ),
        None => (
            AccessSubject::Person {
                organization: context.organization_id(),
                principal: context.principal_id(),
                app_namespace: context.app_namespace(),
            },
            context.organization_id(),
            context.principal_id(),
        ),
    };
    let ask = AccessAsk {
        subject,
        action: AccessAction::ChannelUse,
        resource: AccessResource::Channel {
            id: None,
            owner: &nessa_auth::domain::Owner::person(organization.clone(), owner.clone()),
            made_for: None,
        },
        held: None,
        request: RequestShape::default(),
        target: None,
    };
    match policy.evaluate(&ask) {
        AccessDecision::Allow { .. } => Ok(()),
        AccessDecision::Deny(AccessDenial::Unavailable) => Err("temporarily_unavailable"),
        AccessDecision::Deny(_) => Err("conversation_not_found"),
    }
}
