//! Each turn's token counts, written once to the owners' ledger
//! (docs/state/services/gateway/token-usage-ledger.md).
//!
//! The SDK saves a turn's counts in its settlement, so the history is where
//! they are kept and the ledger row is written from it, keyed by the turn:
//!
//! ```text
//! prompt result ──counts──▶ settlement saved (history) ──▶ receipt settles
//!                                   │                         └─record one turn─▶ ledger
//!                                   └─before the unfinished mark is cleared─record every turn─▶ ledger
//! ```
//!
//! A gateway that stops between the settlement and the row keeps the mark,
//! so its next start reads the history again and writes what is missing.
//! Every write after the first is a no-op.
use super::ConversationService;
use crate::application::{session_key::conversation_session, ConversationError, TurnUsage};
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::application::agent_execution::sessions::SessionSnapshot;
use std::sync::Arc;

impl ConversationService {
    /// Bind where each turn's token counts are recorded. A second bind is
    /// ignored. Unbound, nothing is recorded.
    pub fn bind_usage_ledger(&self, ledger: Arc<dyn crate::application::UsageLedger>) {
        let _ = self.inner.usage_ledger.set(ledger);
    }

    /// Record what turn `execution` of `id` spent, when its settlement in
    /// `snapshot` carries counts. A failure is logged: the unfinished mark
    /// stays until [`Self::record_settled_usage`] has written it.
    pub(super) async fn record_turn_usage(
        &self,
        id: &ConversationId,
        snapshot: Option<&SessionSnapshot>,
        execution: &str,
    ) {
        let turns = snapshot.map_or_else(Vec::new, |snapshot| {
            settled_usage(id, snapshot, |each| each == execution)
        });
        if let Err(error) = self.record_usage(turns).await {
            tracing::warn!(conversation_id = %id, execution_id = execution, %error, "a turn's token usage could not be recorded; it is recorded before the conversation's unfinished mark is cleared");
        }
    }

    /// Record every settled turn in `id`'s history that carries counts, read
    /// from `snapshot` or, without one, from the saved history. Called before
    /// the unfinished mark is cleared, so a row missed when a turn settled is
    /// written then, and a mark is never cleared over a missing one.
    pub(super) async fn record_settled_usage(
        &self,
        id: &ConversationId,
        snapshot: Option<&SessionSnapshot>,
    ) -> Result<(), ConversationError> {
        if self.inner.usage_ledger.get().is_none() {
            return Ok(());
        }
        let turns = match snapshot {
            Some(snapshot) => settled_usage(id, snapshot, |_| true),
            None => {
                let committed = self
                    .inner
                    .storage
                    .read_committed(conversation_session(id))
                    .await?;
                committed
                    .as_ref()
                    .and_then(|session| session.snapshot())
                    .map_or_else(Vec::new, |snapshot| settled_usage(id, snapshot, |_| true))
            }
        };
        self.record_usage(turns).await
    }

    async fn record_usage(&self, turns: Vec<TurnUsage>) -> Result<(), ConversationError> {
        match self.inner.usage_ledger.get() {
            Some(ledger) if !turns.is_empty() => ledger.record(turns).await,
            _ => Ok(()),
        }
    }
}

/// The counts each settlement in `snapshot` whose turn `wanted` names saved.
fn settled_usage(
    id: &ConversationId,
    snapshot: &SessionSnapshot,
    wanted: impl Fn(&str) -> bool,
) -> Vec<TurnUsage> {
    snapshot
        .invocations
        .iter()
        .filter(|record| wanted(record.request.execution_id.as_str()))
        .filter_map(|record| {
            let usage = *record.provider_report.as_ref()?.usage()?;
            Some(TurnUsage {
                conversation_id: id.clone(),
                execution_id: record.request.execution_id.clone(),
                usage,
            })
        })
        .collect()
}
