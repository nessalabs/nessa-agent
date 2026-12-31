use async_trait::async_trait;
use nessa_auth::domain::CredentialId;
use nessa_contract_people::methods::{GrantsRevoke, GrantsSet};
use nessa_contract_people::methods::{GrantsRevokeError, GrantsSetError};
use nessa_contract_people::shapes::{GrantsRevokeParams, GrantsSetParams, GrantsSetResult};
use nessa_conversation::application::{
    load_conversation, AccessAction, ConversationCaller, ConversationError, OwnerAccess,
};
use nessa_conversation::domain::ShareAccess;
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::shapes::SessionMutationResult;
use nessa_session_view::domain::ConversationId;

use super::refusals::FromGrants;
use super::wire::{capabilities, chat, credential, revision, tool_policy};
use super::{invalid, ChatGrant, ChatGrants, ChatGrantsArea, ChatRevoke, WebhookGrants};

#[async_trait]
impl Handle<GrantsSet> for ChatGrantsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: GrantsSetParams,
    ) -> Result<GrantsSetResult, Refused<GrantsSetError>> {
        let chat = chat(&params.session_id)?;
        let grants = self.grants(caller, AccessAction::Share, &chat).await?;
        let grant = ChatGrant {
            caller: by(caller, &params.request_id),
            chat,
            credential: credential(params.credential_id)?,
            capabilities: capabilities(&params.capabilities)?,
            policy: params.policy.map(tool_policy).transpose()?,
            expected_revision: revision(params.if_revision)?,
            at_ms: self.clock.unix_milliseconds(),
        };
        ShareAccess::new(grant.capabilities, grant.policy.clone()).map_err(|_| invalid())?;
        let (who, chat, target) = (&grant.caller, &grant.chat, &grant.credential);
        let webhook = self.webhook(grants, AccessAction::Act, who, chat, target);
        let shared = match webhook.await? {
            Some(webhooks) => webhooks.share(grants.clone(), grant).await,
            None => grants.share(grant).await,
        };
        let shared = shared.map_err(GrantsSetError::asked);
        match &shared {
            Ok(shared) if shared.applied => {
                self.reviews_may_have_changed();
                self.reaches_may_have_changed();
            }
            Err(Refused::Unknown(_) | Refused::UnknownShared(_)) => {
                self.reaches_may_have_changed();
            }
            Ok(_) | Err(Refused::Because(_) | Refused::Shared(_)) => {}
        }
        let shared = shared?;
        Ok(GrantsSetResult {
            request_id: params.request_id,
            applied: shared.applied,
            revision: shared.policy_revision,
        })
    }
}

#[async_trait]
impl Handle<GrantsRevoke> for ChatGrantsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: GrantsRevokeParams,
    ) -> Result<SessionMutationResult, Refused<GrantsRevokeError>> {
        let chat = chat(&params.session_id)?;
        let grants = self.grants(caller, AccessAction::Unshare, &chat).await?;
        let revoke = ChatRevoke {
            caller: by(caller, &params.request_id),
            chat,
            credential: credential(params.credential_id)?,
            expected_revision: revision(params.if_revision)?,
            at_ms: self.clock.unix_milliseconds(),
        };
        let (who, chat, target) = (&revoke.caller, &revoke.chat, &revoke.credential);
        let webhook = self.webhook(grants, AccessAction::Unshare, who, chat, target);
        let revoked = match webhook.await? {
            Some(webhooks) => webhooks.unshare(grants.clone(), revoke).await,
            None => grants.unshare(revoke).await,
        };
        let revoked = revoked.map_err(GrantsRevokeError::asked);
        match &revoked {
            Ok(true) => {
                self.reviews_may_have_changed();
                self.reaches_may_have_changed();
            }
            Err(Refused::Unknown(_) | Refused::UnknownShared(_)) => {
                self.reaches_may_have_changed();
            }
            Ok(false) | Err(Refused::Because(_) | Refused::Shared(_)) => {}
        }
        let applied = revoked?;
        Ok(SessionMutationResult {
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

    fn reaches_may_have_changed(&self) {
        if let Some(reaches) = &self.reaches {
            reaches.may_have_changed();
        }
    }
}

fn by(caller: &Caller, request: &str) -> ConversationCaller {
    ConversationCaller::signed_in(caller.session(), request.to_owned())
}
