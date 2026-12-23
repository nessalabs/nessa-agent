use super::super::ConversationService;
use super::super::COMMITTED_HISTORY_READS;
use crate::application::session_key::conversation_session;
use crate::application::ConversationError;
use futures_util::FutureExt;
use nessa_agent_domain::agent_execution::executions::ExecutionId;
use nessa_agent_ports::agent_execution::sessions::CommittedCompleteness;
use nessa_agent_ports::agent_execution::sessions::CommittedFreshness;
use nessa_agent_ports::agent_execution::sessions::CommittedSession;
use nessa_agent_ports::agent_execution::sessions::SessionSnapshot;
use nessa_agent_ports::agent_execution::sessions::StorageError;
use nessa_conversation_core::ConversationId;
use nessa_projection::IntoView;
use nessa_projection::Projection;
use nessa_session_view::view::ConversationCapabilities;

impl ConversationService {
    /// The committed history of `id`, and its pending order.
    pub(in crate::application::service) async fn committed_with_order(
        &self,
        id: &ConversationId,
    ) -> Result<(CommittedSession, Vec<ExecutionId>), ConversationError> {
        self.committed_if_present_with_order(id)
            .await?
            .ok_or(ConversationError::NotFound)
    }

    /// Metadata-only creation and an admitted cold preset may precede the
    /// first SDK record. Missing history is distinct from unreadable history.
    pub(in crate::application::service) async fn has_submission(
        &self,
        id: &ConversationId,
        execution: &ExecutionId,
    ) -> Result<bool, ConversationError> {
        Ok(self
            .committed_history(id)
            .await?
            .and_then(|committed| {
                committed.snapshot().map(|snapshot| {
                    snapshot
                        .invocations
                        .iter()
                        .any(|record| &record.request.execution_id == execution)
                })
            })
            .unwrap_or(false))
    }

    pub(in crate::application::service) async fn committed_history(
        &self,
        id: &ConversationId,
    ) -> Result<Option<CommittedSession>, ConversationError> {
        let mut target = None;
        let mut reached = None;
        for _ in 0..COMMITTED_HISTORY_READS {
            let Some(committed) = self.read_committed(id).await? else {
                return match target {
                    None => Ok(None),
                    Some(_) => Err(ConversationError::Unavailable),
                };
            };
            let (incarnation, head) = target.get_or_insert_with(|| {
                (
                    committed.incarnation().to_owned(),
                    committed.observed_head(),
                )
            });
            if committed.incarnation() != incarnation
                || committed.status().freshness() == CommittedFreshness::Unknown
                || !committed.unreadable().is_empty()
                || committed.unreadable_truncated()
                || reached.is_some_and(|last| committed.downloaded() <= last)
            {
                return Err(ConversationError::Unavailable);
            }
            if committed.downloaded() >= *head
                && matches!(
                    committed.status().completeness(),
                    CommittedCompleteness::Complete | CommittedCompleteness::CompleteEmpty
                )
            {
                return Ok(Some(committed));
            }
            reached = Some(committed.downloaded());
        }
        Err(ConversationError::Unavailable)
    }

    pub(in crate::application::service) async fn committed_if_present_with_order(
        &self,
        id: &ConversationId,
    ) -> Result<Option<(CommittedSession, Vec<ExecutionId>)>, ConversationError> {
        let Some(committed) = self.read_committed(id).await? else {
            return Ok(None);
        };
        let order = committed
            .snapshot()
            .map(SessionSnapshot::pending_order)
            .transpose()?
            .unwrap_or_default();
        Ok(Some((committed, order)))
    }

    pub(in crate::application::service) async fn read_committed(
        &self,
        id: &ConversationId,
    ) -> Result<Option<CommittedSession>, ConversationError> {
        let session_id = conversation_session(id);
        let Some(committed) = self
            .inner
            .storage
            .read_committed(session_id.clone())
            .await?
        else {
            return Ok(None);
        };
        if committed.id() != &session_id {
            return Err(ConversationError::Storage(StorageError::IdentityMismatch));
        }
        Ok(Some(committed))
    }

    /// The one fold of committed records with no agent: a fresh read-only
    /// projection, no execution active.
    pub(in crate::application::service) fn detached(
        &self,
        id: &ConversationId,
        committed: &CommittedSession,
        order: &[ExecutionId],
    ) -> Projection {
        let mut projection =
            Projection::new(id.to_string(), ConversationCapabilities::read_only(), None)
                .with_tool_uis(self.inner.tool_uis.clone());
        projection.replace_committed(committed, order, None);
        projection.transcript_state(committed.state().into_view());
        projection
    }
}
