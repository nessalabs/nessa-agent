use std::{
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
    time::UNIX_EPOCH,
};

use nessa_agent_ports::agent_execution::sessions::ArtifactId;
use nessa_data::{params, Dialect, Tx};

use crate::application::{ArtifactEvent, ArtifactEventKind, RecordsError, RemoteEvents};

pub(crate) const EVENT_RETENTION_MS: u64 = 60 * 60 * 1000;
const MAX_RETAINED_EVENTS: i64 = 10_000;
const PRUNE_EVERY_WRITES: u64 = 1_000;

#[derive(Clone)]
pub(super) struct EventWriter {
    origin: Arc<String>,
    writes_since_prune: Arc<AtomicU64>,
}

impl EventWriter {
    pub(super) fn fresh() -> Self {
        Self {
            origin: Arc::new(uuid::Uuid::new_v4().to_string()),
            writes_since_prune: Arc::new(AtomicU64::new(0)),
        }
    }

    pub(super) fn origin(&self) -> &str {
        &self.origin
    }

    pub(super) fn record(
        &self,
        tx: &mut dyn Tx,
        kind: ArtifactEventKind,
        artifact_id: Option<ArtifactId>,
        created_at_ms: u64,
    ) -> Result<(), RecordsError> {
        let kind_text = match kind {
            ArtifactEventKind::Change => "change",
            ArtifactEventKind::Removed => "removed",
        };
        let artifact_text = artifact_id.map(|id| id.to_string());
        tx.execute(
            "INSERT INTO artifact_events(origin, kind, artifact_id, created_at_ms) \
             VALUES(?1, ?2, ?3, ?4)",
            params![
                self.origin.as_str(),
                kind_text,
                artifact_text,
                created_at_ms
            ],
        )?;
        if self.writes_since_prune.fetch_add(1, Ordering::Relaxed) + 1 >= PRUNE_EVERY_WRITES {
            self.writes_since_prune.store(0, Ordering::Relaxed);
            prune(tx, created_at_ms)?;
        }
        Ok(())
    }
}

pub(super) fn wall_now_ms() -> u64 {
    nessa_timer::clock::wall_now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|elapsed| u64::try_from(elapsed.as_millis()).ok())
        .unwrap_or(0)
}

pub(super) fn max_seq(tx: &mut dyn Tx) -> Result<u64, RecordsError> {
    let sql = match tx.dialect() {
        Dialect::Postgres => {
            "SELECT COALESCE(MAX(seq), 0) FROM artifact_events \
             WHERE xid < pg_snapshot_xmin(pg_current_snapshot())"
        }
        Dialect::Sqlite => "SELECT COALESCE(MAX(seq), 0) FROM artifact_events",
    };
    let row = tx.query_one(sql, params![])?;
    Ok(row.get(0)?)
}

pub(super) fn after(
    tx: &mut dyn Tx,
    origin: &str,
    after_seq: u64,
    limit: usize,
) -> Result<RemoteEvents, RecordsError> {
    let fetch = limit.saturating_add(1);
    let sql = match tx.dialect() {
        Dialect::Postgres => {
            "SELECT seq, origin, kind, artifact_id FROM artifact_events \
             WHERE seq > ?1 AND xid < pg_snapshot_xmin(pg_current_snapshot()) \
             ORDER BY seq ASC LIMIT ?2"
        }
        Dialect::Sqlite => {
            "SELECT seq, origin, kind, artifact_id FROM artifact_events \
             WHERE seq > ?1 ORDER BY seq ASC LIMIT ?2"
        }
    };
    let mut rows = tx.query(sql, params![after_seq, fetch])?;
    let has_more = rows.len() > limit;
    if has_more {
        rows.truncate(limit);
    }
    let mut last_seq = after_seq;
    let mut events = Vec::new();
    for row in rows {
        let seq: u64 = row.get(0)?;
        last_seq = seq;
        let row_origin: String = row.get(1)?;
        if row_origin == origin {
            continue;
        }
        let kind_text: String = row.get(2)?;
        let kind = match kind_text.as_str() {
            "change" => ArtifactEventKind::Change,
            "removed" => ArtifactEventKind::Removed,
            other => {
                return Err(RecordsError::Corrupt(format!(
                    "unknown artifact event kind: {other}"
                )))
            }
        };
        let artifact_id = row
            .get::<Option<String>>(3)?
            .map(|text| {
                ArtifactId::parse(&text)
                    .map_err(|error| RecordsError::Corrupt(format!("artifact_id: {error}")))
            })
            .transpose()?;
        events.push(ArtifactEvent {
            seq,
            kind,
            artifact_id,
        });
    }
    Ok(RemoteEvents {
        events,
        last_seq,
        has_more,
    })
}

pub(super) fn prune(tx: &mut dyn Tx, now_ms: u64) -> Result<(), RecordsError> {
    let cutoff = now_ms.saturating_sub(EVENT_RETENTION_MS);
    tx.execute(
        "DELETE FROM artifact_events \
         WHERE created_at_ms < ?1 \
            OR seq <= COALESCE((SELECT MAX(seq) FROM artifact_events), 0) - ?2",
        params![cutoff, MAX_RETAINED_EVENTS],
    )?;
    Ok(())
}
