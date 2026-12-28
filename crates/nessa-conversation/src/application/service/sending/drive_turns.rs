use super::super::{ConversationService, LiveConversation};
use crate::application::drive_tools::DriveTools;
use crate::application::ConversationError;
use nessa_agent_domain::agent_execution::executions::GrantInitiator;
use nessa_agent_engine::handles::Phase;
use nessa_agent_ports::agent_execution::providers::ApprovalMode as ProviderApprovalMode;
use nessa_conversation_core::ConversationId;

impl ConversationService {
    pub(in crate::application::service) async fn admit_drive_turn(
        &self,
        live: &LiveConversation,
        id: &ConversationId,
        grant: &GrantInitiator,
        non_default_mode: bool,
    ) -> Result<(), ConversationError> {
        self.check_drive_turn(live, id, grant, non_default_mode)
            .await
            .unwrap_or(Err(ConversationError::DrivePolicyUnenforceable))
    }

    pub(in crate::application::service) async fn check_drive_turn(
        &self,
        live: &LiveConversation,
        id: &ConversationId,
        grant: &GrantInitiator,
        non_default_mode: bool,
    ) -> Result<Result<(), ConversationError>, ConversationError> {
        let refused = Ok(Err(ConversationError::DrivePolicyUnenforceable));
        let Some(drive) = self.inner.drive.get() else {
            return refused;
        };
        if live.tool_source.is_none() || non_default_mode {
            return refused;
        }
        if self.inner.directory.get().is_some_and(|directory| {
            crate::application::drive_tools::folder_grant_unkept(
                directory,
                grant.grant(),
                live.tool_source,
            )
        }) {
            return refused;
        }
        let _ = live.join_attachment_owner().await;
        if live.agent.state().phase() != Phase::Ready
            || live.agent.settings().approval_mode() != Some(ProviderApprovalMode::Ask)
        {
            return refused;
        }
        match drive
            .grants
            .policy_at(id, grant.grant(), grant.policy_revision())
            .await
        {
            Ok(Some(policy)) => {
                live.admitted_policies
                    .admit(grant.grant(), grant.policy_revision(), policy);
                Ok(Ok(()))
            }
            Ok(None) => refused,
            Err(error) => Err(error),
        }
    }

    pub fn bind_drive_tools(&self, drive: DriveTools) {
        assert!(self.inner.drive.set(drive).is_ok(), "drive wired once");
    }
}
