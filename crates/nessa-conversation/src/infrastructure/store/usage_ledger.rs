//! The token-usage ledger in the metadata file: one row per turn, keyed by
//! the turn, so every write after the first is a no-op
//! (docs/state/services/gateway/token-usage-ledger.md).
use super::{failed, LocalConversationStore};
use crate::application::{ConversationError, ConversationFuture, TurnUsage, UsageLedger};
use nessa_local_database::rusqlite::{params, TransactionBehavior};

/// The row a turn's counts make, owned by whoever owns its conversation now:
/// read in the same statement, so no other write can come between.
const RECORD: &str = "
    INSERT INTO token_usage (organization_id, owner_kind, owner_id, conversation_id,
        execution_id, prompt_id, input, output, reasoning, cache_read, at_ms)
    SELECT organization_id, owner_kind, owner_id, id, ?2, ?3, ?4, ?5, ?6, ?7, ?8
    FROM conversations WHERE id = ?1
    ON CONFLICT (conversation_id, execution_id, prompt_id) DO NOTHING";

fn count(value: Option<u64>) -> Result<Option<i64>, ConversationError> {
    value
        .map(|value| i64::try_from(value).map_err(|_| ConversationError::InvalidInput))
        .transpose()
}

impl UsageLedger for LocalConversationStore {
    fn record(&self, turns: Vec<TurnUsage>) -> ConversationFuture<'_, ()> {
        self.run(move |connection| {
            if turns.is_empty() {
                return Ok(());
            }
            let transaction = connection
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(failed)?;
            {
                let mut statement = transaction.prepare_cached(RECORD).map_err(failed)?;
                for turn in &turns {
                    let usage = &turn.usage;
                    let at_ms = i64::try_from(usage.at_ms())
                        .map_err(|_| ConversationError::InvalidInput)?;
                    statement
                        .execute(params![
                            turn.conversation_id.to_string(),
                            turn.execution_id.as_str(),
                            usage.prompt_id(),
                            count(usage.input())?,
                            count(usage.output())?,
                            count(usage.reasoning())?,
                            count(usage.cache_read())?,
                            at_ms,
                        ])
                        .map_err(failed)?;
                }
            }
            transaction.commit().map_err(failed)
        })
    }
}
