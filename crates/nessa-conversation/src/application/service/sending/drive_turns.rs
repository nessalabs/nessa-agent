use super::super::ConversationService;
use super::super::LiveConversation;
use crate::application::drive_tools::DriveTools;
use crate::application::ConversationError;
use futures_util::FutureExt;
use nessa_agent_domain::agent_execution::executions::GrantInitiator;
use nessa_agent_ports::agent_execution::agents::AttachmentPhase;
use nessa_agent_ports::agent_execution::providers::ApprovalMode as ProviderApprovalMode;
use nessa_conversation_core::ConversationId;
use nessa_projection::IntoView;

impl ConversationService {
    /// [`Self::submit`], written by `writer`. A message admitted while the
    /// conversation is idle — nothing runs, nothing waits — takes the
    /// contexts its apps hold, under the submission lock, and carries them
    /// ahead of what it says: they leave their mounts there and then. If it
    /// is then refused, or fails before the agent was asked, they went
    /// nowhere, and each is reported dropped as the task's
    /// [`Taken`](super::app_reviews::Taken) goes (`ContextDropped{not_sent}`,
    /// by the system); if whether the agent has it is unknown, they follow
    /// it, with no drop recorded. A message refused before the take, queued
    /// behind a turn or steered into one takes none, and leaves them held
    /// (`docs/design/mcp-app-calls.md`, rows C9–C11b).
    ///
    /// An app's message is refused [`ConversationError::TurnRunning`] while a
    /// turn runs or input waits, so it never queues behind the person's own
    /// or fills the queue
    /// (`m11_an_apps_message_waits_for_nobody_it_is_refused_while_a_turn_runs`).
    ///
    /// What M10 guarantees of an app's message (`docs/design/mcp-app-calls.md`):
    /// one admitted in one opening is never sent into another, and its
    /// submission opens none — a closed conversation is not opened again for
    /// it (`m10_a_message_admitted_in_one_opening_is_not_sent_into_another`,
    /// `m10_a_close_that_took_the_lock_first_refuses_an_allowed_message_and_opens_nothing`).
    ///
    /// A failure says how far the submission got: whether the agent was
    /// asked to take it, so that one refused or failed before then is known
    /// not to have reached it ([`SubmitFailure`]). An app's message refused
    /// before then, for whatever reason, while its own apps say its opening
    /// had ended or its mount been released when it was refused, is refused
    /// as that ([`McpAppError::Cancelled`], row M10): the stop or release
    /// came first
    /// (`m10_a_stop_that_ended_the_messages_opening_before_the_enqueue_is_m10_by_the_system`).
    /// One that came after the refusal leaves it as it was
    /// (`m10_a_release_after_a_turn_running_refusal_keeps_turn_running`).
    /// Admit a turn `grant` sends to `live`, or refuse it
    /// `DrivePolicyUnenforceable` (row J26): its agent must ask about every
    /// call outside its Ask-mode floor (Claude or Codex, not OpenCode), run
    /// in the Ask approval mode, attached, with native hooks off, and the
    /// grant's policy at the admitted revision must be read from its journal.
    /// The policy is kept for the conversation, where its calls are checked.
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

    /// [`Self::admit_drive_turn`]'s verdict, or `Err` when the grant's policy
    /// could not be read at all: a resume tells "this grant no longer admits
    /// it" from "not known now", and leaves the second for the next try.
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
        if live.agent.attachment_status().phase() != AttachmentPhase::Attached
            || live.agent.approval_mode() != Some(ProviderApprovalMode::Ask)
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

    /// Bind what checks a Drive grant's tools. A second bind is ignored;
    /// unbound, no Drive turn is admitted.
    pub fn bind_drive_tools(&self, drive: DriveTools) {
        let _ = self.inner.drive.set(drive);
    }
}
