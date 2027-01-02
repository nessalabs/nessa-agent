use crate::live_docs::socket::{BinaryDocTickets, MemoryTicketRedemptions, TicketRedemptions};
use async_trait::async_trait;
use nessa_data::{params, SqlError, SqlSchema, SqlStore};
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc,
};
use uuid::Uuid;
use zeroize::Zeroizing;

const LIVE_DOCS_TICKET_SECRET_ENV: &str = "NESSA_LIVE_DOCS_TICKET_SECRET";
const PRUNE_EVERY: u64 = 64;
const PRUNE_BATCH: i64 = 512;
const PRUNE_GRACE_MS: u64 = 5 * 60 * 1_000;

pub const TICKET_REDEMPTIONS_SCHEMA: SqlSchema = SqlSchema {
    name: "live_doc_ticket_redemptions",
    sqlite: "PRAGMA user_version = 1;
CREATE TABLE live_doc_ticket_redemptions(
    nonce TEXT PRIMARY KEY,
    expires_at_ms INTEGER NOT NULL);
CREATE INDEX live_doc_ticket_redemptions_by_expiry ON live_doc_ticket_redemptions(expires_at_ms);",
    postgres: "CREATE TABLE IF NOT EXISTS live_doc_ticket_redemptions(
    nonce text COLLATE \"C\" PRIMARY KEY,
    expires_at_ms bigint NOT NULL);
CREATE INDEX IF NOT EXISTS live_doc_ticket_redemptions_by_expiry ON live_doc_ticket_redemptions(expires_at_ms);",
    steps: &[],
};

pub struct SqlTicketRedemptions {
    store: SqlStore,
    calls: AtomicU64,
}

impl SqlTicketRedemptions {
    #[must_use]
    pub const fn new(store: SqlStore) -> Self {
        Self {
            store,
            calls: AtomicU64::new(0),
        }
    }
}

#[must_use]
pub fn env_ticket_secret() -> Option<Zeroizing<Vec<u8>>> {
    std::env::var(LIVE_DOCS_TICKET_SECRET_ENV)
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .map(|value| Zeroizing::new(value.into_bytes()))
}

pub fn build_tickets(
    store: Option<SqlStore>,
    secret: Option<&[u8]>,
) -> Result<Arc<BinaryDocTickets>, getrandom::Error> {
    let has_sql = store.is_some();
    let redemptions: Arc<dyn TicketRedemptions> = match store {
        Some(store) => Arc::new(SqlTicketRedemptions::new(store)),
        None => Arc::new(MemoryTicketRedemptions::default()),
    };
    match secret {
        Some(secret) => Ok(Arc::new(BinaryDocTickets::with_secret(secret, redemptions))),
        None if has_sql => {
            let mut ephemeral = Zeroizing::new([0u8; 32]);
            getrandom::fill(&mut *ephemeral)?;
            Ok(Arc::new(BinaryDocTickets::with_secret(
                &*ephemeral,
                redemptions,
            )))
        }
        None => Ok(Arc::new(BinaryDocTickets::new())),
    }
}

pub async fn resolve_tickets<F>(
    store: Option<SqlStore>,
    fallback_secret: F,
) -> Result<Arc<BinaryDocTickets>, String>
where
    F: FnOnce() -> Result<Option<Zeroizing<Vec<u8>>>, Box<dyn std::error::Error + Send + Sync>>
        + Send
        + 'static,
{
    let secret = match env_ticket_secret() {
        Some(secret) => Some(secret),
        None => nessa_telemetry::blocking(fallback_secret)
            .await
            .map_err(|error| error.to_string())?
            .map_err(|error| error.to_string())?,
    };
    build_tickets(store, secret.as_deref().map(Vec::as_slice)).map_err(|error| error.to_string())
}

#[async_trait]
impl TicketRedemptions for SqlTicketRedemptions {
    async fn consume(&self, nonce: Uuid, expires_at_ms: u64, now_ms: u64) -> bool {
        if expires_at_ms <= now_ms {
            return false;
        }
        let prune_before_ms = now_ms.saturating_sub(PRUNE_GRACE_MS);
        let (Ok(expires_at_ms), Ok(prune_before_ms)) =
            (i64::try_from(expires_at_ms), i64::try_from(prune_before_ms))
        else {
            return false;
        };
        let should_prune = self
            .calls
            .fetch_add(1, Ordering::Relaxed)
            .is_multiple_of(PRUNE_EVERY);
        let store = self.store.clone();
        let nonce = nonce.to_string();
        let outcome = nessa_telemetry::blocking(move || {
            store.write::<bool, SqlError>(|tx| {
                if should_prune {
                    tx.execute(
                        "DELETE FROM live_doc_ticket_redemptions
                         WHERE nonce IN (
                             SELECT nonce FROM live_doc_ticket_redemptions
                             WHERE expires_at_ms <= ?
                             ORDER BY expires_at_ms
                             LIMIT ?
                         )",
                        params![prune_before_ms, PRUNE_BATCH],
                    )?;
                }
                let inserted = tx.execute(
                    "INSERT INTO live_doc_ticket_redemptions(nonce, expires_at_ms)
                     VALUES (?, ?)
                     ON CONFLICT(nonce) DO NOTHING",
                    params![nonce, expires_at_ms],
                )?;
                Ok(inserted == 1)
            })
        })
        .await;
        match outcome {
            Ok(Ok(consumed)) => consumed,
            Ok(Err(error)) => {
                tracing::warn!(%error, "live docs ticket redemption store failed");
                false
            }
            Err(error) => {
                tracing::warn!(%error, "live docs ticket redemption task failed");
                false
            }
        }
    }
}
