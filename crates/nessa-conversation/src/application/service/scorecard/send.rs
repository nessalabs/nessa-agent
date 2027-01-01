use super::{ConversationCaller, ConversationError, ConversationService, ScorecardSteerSend};
use crate::application::{
    metadata_target::load_conversation, RequestedAgent, RequestedConversation, SubmissionMode,
    SubmittedMessage,
};
use crate::domain::ChannelId;
use nessa_chat_ports::scorecard::{
    build_steer_send_prompt, derive_steer_conversation_id, derive_steer_execution_id,
    select_accessible_steers,
};
use nessa_conversation_core::{
    scorecard::{MarkSteersSentResult, ScorecardAction},
    ConversationId,
};
use nessa_types::agents::AgentId;

impl ConversationService {
    pub async fn scorecard_send_steers(
        &self,
        caller: ConversationCaller,
        session_id: ConversationId,
        send: ScorecardSteerSend,
    ) -> Result<String, ConversationError> {
        if send.request_id.trim().is_empty()
            || send.steer_ids.is_empty()
            || send.steer_ids.len() > 200
            || send.prompt.trim().is_empty()
        {
            return Err(ConversationError::InvalidInput);
        }
        let agent = AgentId::parse(&send.agent_id).ok_or(ConversationError::InvalidInput)?;

        let target = self
            .authorize_scorecard(
                &caller,
                &session_id,
                ScorecardAction::SendSteers,
                Some(send.place),
            )
            .await?;
        let store = self
            .scorecard_store()
            .cloned()
            .ok_or(ConversationError::MethodUnavailable)?;

        let org_str = target.record.organization().as_str().to_owned();
        let owner_key = target.catalogue_owner_id.clone();
        let new_session_id = derive_steer_conversation_id(&org_str, &owner_key, &send.request_id)
            .ok_or(ConversationError::InvalidInput)?;
        let _send_guard = self.inner.records.steer_sends().lock(&new_session_id).await;

        if let Some(existing) = store
            .find_steer_send_request(&org_str, &owner_key, &send.request_id)
            .map_err(|_| ConversationError::Unavailable)?
        {
            return Ok(existing.started_conversation_id);
        }

        let loaded = store
            .get_steers_by_ids(&org_str, &send.steer_ids)
            .map_err(|_| ConversationError::Unavailable)?;

        let session_str = session_id.to_string();
        let is_named_channel = target.project_id != ChannelId::DEFAULT;
        let ordered = select_accessible_steers(
            &loaded,
            &send.steer_ids,
            &session_str,
            &target.catalogue_owner_id,
            &target.project_id,
            is_named_channel,
        );
        if ordered.is_empty() {
            return Err(ConversationError::InvalidInput);
        }
        let included_ids: Vec<String> = ordered.iter().map(|s| s.steer_id.clone()).collect();

        let channel = if is_named_channel {
            ChannelId::new(&target.project_id).ok()
        } else {
            None
        };
        let model = self
            .resolve_steer_send_model(agent, &target.record, channel.as_ref())
            .await;

        if load_conversation(self.inner.metadata.as_ref(), &new_session_id)
            .await?
            .is_none()
        {
            let create_caller = ConversationCaller {
                action_id: format!("scorecard-create-{}", send.request_id),
                ..caller.clone()
            };
            let requested = RequestedConversation {
                agent: Some(RequestedAgent::Known(agent)),
                model,
                approval_mode: Some(target.record.approval_mode()),
                channel,
                ..Default::default()
            };
            self.create(new_session_id.clone(), create_caller, requested)
                .await?;
        }

        let full_prompt = build_steer_send_prompt(&send.prompt, &ordered);
        let submit_caller = ConversationCaller {
            action_id: format!("scorecard-send-{}", send.request_id),
            ..caller
        };
        let execution_id = derive_steer_execution_id(&send.request_id);
        self.submit(
            new_session_id.clone(),
            submit_caller,
            execution_id,
            SubmittedMessage {
                text: full_prompt,
                ..Default::default()
            },
            SubmissionMode::Queue,
        )
        .await?;

        let now_ms = self.inner.clock.unix_milliseconds();
        let started_str = new_session_id.to_string();
        let result = store
            .mark_steers_sent(
                &org_str,
                &owner_key,
                &send.request_id,
                &started_str,
                &included_ids,
                now_ms,
            )
            .map_err(|_| ConversationError::Unavailable)?;

        Ok(match result {
            MarkSteersSentResult::Recorded {
                started_conversation_id,
                ..
            }
            | MarkSteersSentResult::Existing {
                started_conversation_id,
                ..
            } => started_conversation_id,
        })
    }

    async fn resolve_steer_send_model(
        &self,
        agent: AgentId,
        target: &crate::domain::Conversation,
        channel: Option<&ChannelId>,
    ) -> Option<String> {
        if target.agent() == Some(agent) {
            return Some(target.model().as_str().to_owned());
        }
        if let (Some(store), Some(ch_id)) = (self.channel_store(), channel) {
            if let Ok(Some(ch)) = store.get(ch_id).await {
                if ch.defaults().agent == agent {
                    return Some(ch.defaults().model.as_str().to_owned());
                }
            }
        }
        if let Ok(Some(configured)) = self.inner.agents.source.resolve(agent).await {
            return Some(configured.provider.identity().model_id().to_owned());
        }
        None
    }
}
