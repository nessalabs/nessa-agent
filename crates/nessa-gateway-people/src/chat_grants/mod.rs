mod changing;
mod follow;
mod listing;
mod refusals;
mod wire;

pub use follow::{Grants, GrantsFollow};

use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth::application::ports::{AccessReader, Clock};
use nessa_auth::domain::{CredentialId, Resource};
use nessa_contract_people::methods::{GrantsList, GrantsRevoke, GrantsSet};
use nessa_conversation::application::{
    paired_owner_may, AccessAction, ConversationAccessPolicyEvaluator, ConversationCaller,
    ConversationError, ConversationRepository, GrantedShare, ReceiverAuthority, ReviewBoard,
    ShareConversation, ShareGrants,
};
use nessa_conversation::domain::{Capabilities, ToolPolicy};
use nessa_gateway_frame::{Caller, Refused, Routes};
use nessa_product_values::SharedRefusal;
use nessa_session_view::domain::ConversationId;
use nessa_session_view::fence_capture::FenceCapture;

use crate::groups::WhoReaches;
use crate::pairing::binding;
use refusals::FromGrants;

pub struct ChatGrant {
    pub caller: ConversationCaller,
    pub chat: ConversationId,
    pub credential: CredentialId,
    pub capabilities: Capabilities,
    pub policy: Option<ToolPolicy>,
    pub expected_revision: Option<u64>,
    pub at_ms: u64,
}

pub struct ChatRevoke {
    pub caller: ConversationCaller,
    pub chat: ConversationId,
    pub credential: CredentialId,
    pub expected_revision: Option<u64>,
    pub at_ms: u64,
}

#[async_trait]
pub trait WebhookGrants: Send + Sync {
    async fn is_webhook(&self, credential: &CredentialId) -> Result<bool, ConversationError>;

    async fn share(
        &self,
        grants: Arc<ChatGrants>,
        grant: ChatGrant,
    ) -> Result<GrantedShare, ConversationError>;

    async fn unshare(
        &self,
        grants: Arc<ChatGrants>,
        revoke: ChatRevoke,
    ) -> Result<bool, ConversationError>;
}

pub struct ChatGrants {
    pub conversations: Arc<dyn ConversationRepository>,
    pub devices: Arc<dyn ReceiverAuthority>,
    pub grants: Arc<dyn ShareGrants>,
    pub access: Arc<dyn AccessReader>,
    pub gateway: Resource,
    pub policy: Arc<dyn ConversationAccessPolicyEvaluator>,
    pub inventory: Option<Arc<dyn FenceCapture>>,
}

impl ChatGrants {
    fn command(&self) -> ShareConversation<'_> {
        ShareConversation {
            conversations: self.conversations.as_ref(),
            receivers: self.devices.as_ref(),
            grants: self.grants.as_ref(),
            access: self.access.as_ref(),
            gateway: &self.gateway,
            policy: self.policy.as_ref(),
            inventory: self.inventory.as_deref(),
        }
    }

    pub async fn unshare(&self, revoke: ChatRevoke) -> Result<bool, ConversationError> {
        let ChatRevoke {
            caller,
            chat,
            credential,
            expected_revision,
            at_ms,
        } = revoke;
        let command = self.command();
        let revoked = command.unshare(caller, chat, credential, expected_revision, at_ms);
        revoked.await
    }

    async fn share(&self, grant: ChatGrant) -> Result<GrantedShare, ConversationError> {
        let ChatGrant {
            caller,
            chat,
            credential,
            capabilities,
            policy,
            expected_revision,
            at_ms,
        } = grant;
        let command = self.command();
        let shared = command.share(
            caller,
            chat,
            credential,
            capabilities,
            policy,
            expected_revision,
            at_ms,
        );
        shared.await
    }
}

pub struct ChatGrantsArea {
    pub grants: Option<Arc<ChatGrants>>,
    pub webhooks: Option<Arc<dyn WebhookGrants>>,
    pub reviews: Option<Arc<dyn ReviewBoard>>,
    pub clock: Arc<dyn Clock>,
    pub reaches: Option<Arc<dyn WhoReaches>>,
}

impl ChatGrantsArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<GrantsSet, _>(&area)
            .on::<GrantsRevoke, _>(&area)
            .on::<GrantsList, _>(&area)
    }

    async fn grants<E: FromGrants>(
        &self,
        caller: &Caller,
        action: AccessAction,
        chat: &ConversationId,
    ) -> Result<&Arc<ChatGrants>, Refused<E>> {
        let not_here = Refused::Shared(SharedRefusal::NotSupported);
        let grants = self.grants.as_ref().ok_or(not_here)?;
        let Some(device) = binding(grants.devices.as_ref(), caller).await? else {
            return Ok(grants);
        };
        let may = paired_owner_may(
            grants.conversations.as_ref(),
            grants.grants.as_ref(),
            grants.policy.as_ref(),
            &device,
            caller.principal(),
            action,
            chat,
        );
        match may.await {
            true => Ok(grants),
            false => Err(Refused::Shared(SharedRefusal::NotAllowed)),
        }
    }
}

fn invalid<E>() -> Refused<E> {
    Refused::Shared(SharedRefusal::InvalidRequest)
}
