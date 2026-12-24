use async_trait::async_trait;
use nessa_auth::domain::CredentialId;
use nessa_contract_people::methods::{ConversationShare, ConversationUnshare};
use nessa_contract_people::methods::{ConversationShareError, ConversationUnshareError};
use nessa_contract_people::shapes::{
    ConversationShareParams, ConversationShareResult, ConversationUnshareParams,
};
use nessa_conversation::application::{
    load_conversation, AccessAction, ConversationCaller, ConversationError, OwnerAccess,
};
use nessa_conversation::domain::ShareAccess;
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::shapes::ConversationMutationResult;
use nessa_session_view::domain::ConversationId;

use super::refusals::FromGrants;
use super::wire::{capabilities, chat, credential, revision, tool_policy};
use super::{invalid, ChatGrant, ChatGrants, ChatGrantsArea, ChatRevoke, WebhookGrants};

#[async_trait]
impl Handle<ConversationShare> for ChatGrantsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ConversationShareParams,
    ) -> Result<ConversationShareResult, Refused<ConversationShareError>> {
        let chat = chat(&params.conversation_id)?;
        let grants = self.grants(caller, AccessAction::Share, &chat).await?;
        let grant = ChatGrant {
            caller: by(caller, &params.request_id),
            chat,
            credential: credential(params.credential_id)?,
            capabilities: capabilities(&params.capabilities)?,
            policy: params.policy.map(tool_policy).transpose()?,
            expected_revision: revision(params.expected_policy_revision)?,
            at_ms: self.clock.unix_milliseconds(),
        };
        ShareAccess::new(grant.capabilities, grant.policy.clone()).map_err(|_| invalid())?;
        let (who, chat, target) = (&grant.caller, &grant.chat, &grant.credential);
        let webhook = self.webhook(grants, AccessAction::Act, who, chat, target);
        let shared = match webhook.await? {
            Some(webhooks) => webhooks.share(grants.clone(), grant).await,
            None => grants.share(grant).await,
        };
        let shared = shared.map_err(ConversationShareError::asked)?;
        if shared.applied {
            self.reviews_may_have_changed();
        }
        Ok(ConversationShareResult {
            request_id: params.request_id,
            applied: shared.applied,
            policy_revision: shared.policy_revision,
        })
    }
}

#[async_trait]
impl Handle<ConversationUnshare> for ChatGrantsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ConversationUnshareParams,
    ) -> Result<ConversationMutationResult, Refused<ConversationUnshareError>> {
        let chat = chat(&params.conversation_id)?;
        let grants = self.grants(caller, AccessAction::Unshare, &chat).await?;
        let revoke = ChatRevoke {
            caller: by(caller, &params.request_id),
            chat,
            credential: credential(params.credential_id)?,
            expected_revision: revision(params.expected_policy_revision)?,
            at_ms: self.clock.unix_milliseconds(),
        };
        let (who, chat, target) = (&revoke.caller, &revoke.chat, &revoke.credential);
        let webhook = self.webhook(grants, AccessAction::Unshare, who, chat, target);
        let revoked = match webhook.await? {
            Some(webhooks) => webhooks.unshare(grants.clone(), revoke).await,
            None => grants.unshare(revoke).await,
        };
        let applied = revoked.map_err(ConversationUnshareError::asked)?;
        if applied {
            self.reviews_may_have_changed();
        }
        Ok(ConversationMutationResult {
            request_id: params.request_id,
            applied,
        })
    }
}

impl ChatGrantsArea {
    async fn webhook<E: FromGrants>(
        &self,
        grants: &ChatGrants,
        action: AccessAction,
        caller: &ConversationCaller,
        chat: &ConversationId,
        target: &CredentialId,
    ) -> Result<Option<&dyn WebhookGrants>, Refused<E>> {
        let Some(webhooks) = self.webhooks.as_deref() else {
            return Ok(None);
        };
        let hook = async {
            caller.actor()?;
            let conversation = load_conversation(grants.conversations.as_ref(), chat).await?;
            OwnerAccess::new(grants.policy.as_ref()).admit_to(
                action,
                &conversation.ok_or(ConversationError::NotFound)?,
                &caller.organization_id,
                &caller.principal_id,
            )?;
            webhooks.is_webhook(target).await
        };
        let hook = hook.await.map_err(E::before)?;
        Ok(hook.then_some(webhooks))
    }

    fn reviews_may_have_changed(&self) {
        if let Some(reviews) = &self.reviews {
            reviews.recheck_visibility();
        }
    }
}

fn by(caller: &Caller, request: &str) -> ConversationCaller {
    ConversationCaller::signed_in(caller.session(), request.to_owned())
}
