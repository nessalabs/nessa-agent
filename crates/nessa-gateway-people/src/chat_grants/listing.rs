use async_trait::async_trait;
use nessa_auth::domain::CredentialId;
use nessa_contract_people::methods::ConversationShares;
use nessa_contract_people::methods::ConversationSharesError;
use nessa_contract_people::{
    limits::MAX_SHARE_PAGE,
    shapes::{
        ConversationShare as Listed, ConversationSharesCursor, ConversationSharesParams,
        ConversationSharesResult,
    },
};
use nessa_conversation::application::{
    AccessAction, ConversationCaller, ShareGrant, MAX_POLICY_REVISION,
};
use nessa_gateway_frame::{Caller, Handle, Refused};

use super::refusals::FromGrants;
use super::wire::{chat, wire_capabilities, wire_policy};
use super::{invalid, ChatGrantsArea};

#[async_trait]
impl Handle<ConversationShares> for ChatGrantsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ConversationSharesParams,
    ) -> Result<ConversationSharesResult, Refused<ConversationSharesError>> {
        let chat = chat(&params.conversation_id)?;
        let size = usize::try_from(params.page_size).ok();
        let size = size.filter(|size| (1..=MAX_SHARE_PAGE).contains(size));
        let size = size.ok_or(invalid())?;
        let after = params.cursor;
        if !after.as_ref().is_none_or(is_a_cursor) {
            return Err(invalid());
        }
        let grants = self.grants(caller, AccessAction::Shares, &chat).await?;
        let by = ConversationCaller::signed_in(caller.session(), caller.frame().to_owned());
        let held = grants.command().shares(&by, &chat).await;
        let held = held.map_err(ConversationSharesError::asked)?;
        let (items, cursor) = page(&held.grants, after.as_ref(), size);
        Ok(ConversationSharesResult {
            items,
            cursor,
            change_revision: held.change_revision,
        })
    }
}

fn is_a_cursor(cursor: &ConversationSharesCursor) -> bool {
    CredentialId::new(cursor.credential_id.clone()).is_ok()
        && cursor.granted_at_ms <= MAX_POLICY_REVISION
}

fn page(
    grants: &[ShareGrant],
    after: Option<&ConversationSharesCursor>,
    size: usize,
) -> (Vec<Listed>, Option<ConversationSharesCursor>) {
    let seen = |grant: &ShareGrant| {
        after.is_some_and(|after| {
            (grant.granted_at_ms, grant.credential_id.as_str())
                <= (after.granted_at_ms, after.credential_id.as_str())
        })
    };
    let start = grants.partition_point(seen);
    let rest = &grants[start..];
    let here = &rest[..size.min(rest.len())];
    let last = here.last().filter(|_| here.len() < rest.len());
    let next = last.map(|grant| ConversationSharesCursor {
        granted_at_ms: grant.granted_at_ms,
        credential_id: grant.credential_id.as_str().to_owned(),
    });
    (here.iter().map(listed).collect(), next)
}

fn listed(grant: &ShareGrant) -> Listed {
    Listed {
        credential_id: grant.credential_id.as_str().to_owned(),
        capabilities: wire_capabilities(grant.access.capabilities()),
        policy: grant.access.policy().map(wire_policy),
        policy_revision: grant.policy_revision,
        granted_at_ms: grant.granted_at_ms,
    }
}
