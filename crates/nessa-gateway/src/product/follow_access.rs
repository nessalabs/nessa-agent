use super::chat_access::ChatAccess;
use super::conversation::{read_view, ReadView};
use super::read_access::{admit_conversation, admit_index_rows, admit_list, CatalogueReader};
use super::shared_chat;
use crate::conversation::application::{
    ConversationAccessPolicyEvaluator, ConversationError, ConversationService,
    GrantedConversationRead, ReadOpening, Reader,
};
use nessa_auth::application::session::AuthenticatedSession;
use nessa_auth::domain::PrincipalId;
use nessa_contract_sessions::shapes::SessionView;
use nessa_peer_gateways::infrastructure::PeerLiveRecordSelection;
use nessa_product_values::shapes::SessionSummary;
use nessa_projection::CommittedCursor;
use nessa_session_view::domain::ConversationId;
use std::sync::Arc;
use tokio::sync::watch;

pub type FollowedChatView = (
    SessionView,
    Option<CommittedCursor>,
    Option<PeerLiveRecordSelection>,
    bool,
);
pub type FollowListReader = (
    Reader,
    PrincipalId,
    Option<Arc<dyn ConversationAccessPolicyEvaluator>>,
);

impl ChatAccess {
    pub async fn admit_follow_conversation(
        &self,
        session: &AuthenticatedSession,
        chat: &ConversationId,
    ) -> Result<Option<GrantedConversationRead>, &'static str> {
        admit_conversation(self.state(), session, chat).await
    }

    pub async fn may_be_copied(
        &self,
        session: &AuthenticatedSession,
        chat: &ConversationId,
    ) -> Result<bool, ConversationError> {
        shared_chat::may_be_copied(self.state(), session, chat).await
    }

    pub async fn read_follow_view(
        &self,
        service: &ConversationService,
        session: &AuthenticatedSession,
        chat: &ConversationId,
        request_id: &str,
        opening: ReadOpening,
        granted: Option<&GrantedConversationRead>,
    ) -> Result<FollowedChatView, ConversationError> {
        let ReadView {
            view,
            cursor,
            live_route,
            copied,
        } = read_view(
            self.state(),
            service,
            session,
            chat,
            request_id,
            opening,
            granted,
        )
        .await?;
        Ok((view, cursor, live_route, copied))
    }

    pub fn shared_chat_changes(&self) -> Option<watch::Receiver<u64>> {
        self.state()
            .linking
            .peers
            .as_ref()
            .map(|peers| peers.shared_chat_changes())
    }

    pub fn live_record_changes(&self) -> Option<watch::Receiver<u64>> {
        self.state()
            .linking
            .peers
            .as_ref()
            .filter(|peers| peers.live_records_enabled())
            .map(|peers| peers.live_record_changes())
    }

    pub fn hold_live_record(
        &self,
        selection: PeerLiveRecordSelection,
    ) -> Option<Box<dyn Send + 'static>> {
        self.state()
            .linking
            .peers
            .as_ref()
            .and_then(|peers| peers.hold_live_record(selection))
            .map(|lease| Box::new(lease) as Box<dyn Send + 'static>)
    }

    pub async fn admit_follow_list(
        &self,
        session: &AuthenticatedSession,
    ) -> Result<FollowListReader, &'static str> {
        let CatalogueReader {
            reader,
            owner,
            policy,
        } = admit_list(self.state(), session).await?;
        Ok((reader, owner, policy))
    }

    pub async fn admit_follow_index_rows(
        &self,
        session: &AuthenticatedSession,
        ids: &[String],
    ) -> Result<(), ConversationError> {
        admit_index_rows(self.state(), session, ids.iter().map(String::as_str)).await
    }

    pub fn access_policy_built_from(&self) -> String {
        self.state()
            .reads
            .conversation_access
            .as_ref()
            .map_or_else(String::new, |policy| policy.built_from().to_owned())
    }

    pub async fn paired_grant_reach(
        &self,
        receiver_id: &str,
    ) -> Result<Option<Vec<(String, String, u64)>>, ConversationError> {
        let Some((_, _, grants)) = self.state().reads.passive_read.as_ref() else {
            return Ok(None);
        };
        let held = grants.grant_log_since(receiver_id, None).await?;
        let entries = held
            .entries
            .into_iter()
            .filter_map(|grant| {
                let held = grant.held?;
                Some((
                    grant.conversation_id,
                    held.capabilities,
                    held.policy_revision,
                ))
            })
            .collect();
        Ok(Some(entries))
    }

    pub async fn sees_shared_catalogue(
        &self,
        session: &AuthenticatedSession,
    ) -> Result<bool, ConversationError> {
        shared_chat::catalogue_admitted(self.state(), session, true).await
    }

    pub async fn list_shared(
        &self,
        archived: bool,
    ) -> Result<(Vec<SessionSummary>, bool), ConversationError> {
        let state = self.state();
        let Some(source) = shared_chat::source(state) else {
            return Ok((Vec::new(), true));
        };
        match source.list(archived).await {
            Ok(catalogue) => {
                let local = shared_chat::local_ids(state, &catalogue.rows).await?;
                let rows = shared_chat::omit_local(catalogue.rows, &local);
                Ok((rows, catalogue.complete))
            }
            Err(error) => {
                tracing::warn!(%error, "shared conversations could not be read for the list");
                Ok((Vec::new(), false))
            }
        }
    }
}
