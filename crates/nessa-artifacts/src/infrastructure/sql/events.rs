use std::{
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
    time::UNIX_EPOCH,
};

use nessa_agent_ports::agent_execution::sessions::ArtifactId;
use nessa_data::{params, Dialect, Tx};

use crate::application::{
    ArtifactEvent, ArtifactEventKind, EventCursor, RecordsError, RemoteEvents,
};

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

fn parse_xid(text: &str) -> Result<u64, RecordsError> {
    text.parse::<u64>()
        .map_err(|error| RecordsError::Corrupt(format!("artifact event xid {text:?}: {error}")))
}

fn watermark(tx: &mut dyn Tx) -> Result<EventCursor, RecordsError> {
    let row = match tx.dialect() {
        Dialect::Postgres => tx.query_opt(
            "SELECT xid::text, seq FROM artifact_event_watermark WHERE id = 1",
            params![],
        )?,
        Dialect::Sqlite => tx.query_opt(
            "SELECT '0', seq FROM artifact_event_watermark WHERE id = 1",
            params![],
        )?,
    };
    match row {
        Some(row) => Ok(EventCursor {
            xid: parse_xid(&row.get::<String>(0)?)?,
            seq: row.get(1)?,
        }),
        None => Ok(EventCursor::default()),
    }
}

pub(super) fn max_cursor(tx: &mut dyn Tx) -> Result<EventCursor, RecordsError> {
    let visible = match tx.dialect() {
        Dialect::Postgres => {
            let row = tx.query_opt(
                "SELECT xid::text, seq FROM artifact_events \
                 WHERE xid < pg_snapshot_xmin(pg_current_snapshot()) \
                 ORDER BY xid DESC, seq DESC LIMIT 1",
                params![],
            )?;
            match row {
                Some(row) => EventCursor {
                    xid: parse_xid(&row.get::<String>(0)?)?,
                    seq: row.get(1)?,
                },
                None => EventCursor::default(),
            }
        }
        Dialect::Sqlite => {
            let row = tx.query_one(
                "SELECT COALESCE(MAX(seq), 0) FROM artifact_events",
                params![],
            )?;
            EventCursor {
                xid: 0,
                seq: row.get(0)?,
            }
        }
    };
    Ok(visible.max(watermark(tx)?))
}

pub(super) fn after(
    tx: &mut dyn Tx,
    origin: &str,
    after: EventCursor,
    limit: usize,
) -> Result<RemoteEvents, RecordsError> {
    let pruned = watermark(tx)?;
    let lagged = pruned > after;
    let start = if lagged { pruned } else { after };
    let fetch = limit.saturating_add(1);
    let mut rows = match tx.dialect() {
        Dialect::Postgres => {
            let xid_text = start.xid.to_string();
            tx.query(
                "SELECT xid::text, seq, origin, kind, artifact_id FROM artifact_events \
                 WHERE (xid, seq) > (?1::text::xid8, ?2) \
                   AND xid < pg_snapshot_xmin(pg_current_snapshot()) \
                 ORDER BY xid ASC, seq ASC LIMIT ?3",
                params![xid_text, start.seq, fetch],
            )?
        }
        Dialect::Sqlite => tx.query(
            "SELECT '0', seq, origin, kind, artifact_id FROM artifact_events \
             WHERE seq > ?1 ORDER BY seq ASC LIMIT ?2",
            params![start.seq, fetch],
        )?,
    };
    let has_more = rows.len() > limit;
    if has_more {
        rows.truncate(limit);
    }
    let mut last_cursor = start;
    let mut events = Vec::new();
    for row in rows {
        let xid = parse_xid(&row.get::<String>(0)?)?;
        let seq: u64 = row.get(1)?;
        last_cursor = EventCursor { xid, seq };
        let row_origin: String = row.get(2)?;
        if row_origin == origin {
            continue;
        }
        let kind_text: String = row.get(3)?;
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
            .get::<Option<String>>(4)?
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
        last_cursor,
        has_more,
        lagged,
    })
}

pub(super) fn prune(tx: &mut dyn Tx, now_ms: u64) -> Result<(), RecordsError> {
    let cutoff = now_ms.saturating_sub(EVENT_RETENTION_MS);
    match tx.dialect() {
        Dialect::Postgres => {
            let pruned = tx.query_opt(
                "SELECT xid::text, seq FROM artifact_events \
                 WHERE (created_at_ms < ?1 \
                    OR seq <= COALESCE((SELECT MAX(seq) FROM artifact_events), 0) - ?2) \
                   AND xid < pg_snapshot_xmin(pg_current_snapshot()) \
                 ORDER BY xid DESC, seq DESC LIMIT 1",
                params![cutoff, MAX_RETAINED_EVENTS],
            )?;
            if let Some(row) = pruned {
                let xid_text: String = row.get(0)?;
                let seq: u64 = row.get(1)?;
                tx.execute(
                    "INSERT INTO artifact_event_watermark(id, xid, seq) \
                     VALUES(1, ?1::text::xid8, ?2) \
                     ON CONFLICT(id) DO UPDATE SET \
                       xid = CASE WHEN (excluded.xid, excluded.seq) > \
                                       (artifact_event_watermark.xid, artifact_event_watermark.seq) \
                                  THEN excluded.xid ELSE artifact_event_watermark.xid END, \
                       seq = CASE WHEN (excluded.xid, excluded.seq) > \
                                       (artifact_event_watermark.xid, artifact_event_watermark.seq) \
                                  THEN excluded.seq ELSE artifact_event_watermark.seq END",
                    params![xid_text, seq],
                )?;
                tx.execute(
                    "DELETE FROM artifact_events \
                     WHERE (created_at_ms < ?1 \
                        OR seq <= COALESCE((SELECT MAX(seq) FROM artifact_events), 0) - ?2) \
                       AND (xid, seq) <= (?3::text::xid8, ?4)",
                    params![cutoff, MAX_RETAINED_EVENTS, xid_text, seq],
                )?;
            }
        }
        Dialect::Sqlite => {
            let pruned: u64 = tx
                .query_one(
                    "SELECT COALESCE(MAX(seq), 0) FROM artifact_events \
                     WHERE created_at_ms < ?1 \
                        OR seq <= COALESCE((SELECT MAX(seq) FROM artifact_events), 0) - ?2",
                    params![cutoff, MAX_RETAINED_EVENTS],
                )?
                .get(0)?;
            if pruned > 0 {
                tx.execute(
                    "INSERT INTO artifact_event_watermark(id, xid, seq) \
                     VALUES(1, 0, ?1) \
                     ON CONFLICT(id) DO UPDATE SET \
                       seq = CASE WHEN excluded.seq > artifact_event_watermark.seq \
                                  THEN excluded.seq ELSE artifact_event_watermark.seq END",
                    params![pruned],
                )?;
                tx.execute(
                    "DELETE FROM artifact_events \
                     WHERE (created_at_ms < ?1 \
                        OR seq <= COALESCE((SELECT MAX(seq) FROM artifact_events), 0) - ?2) \
                       AND seq <= ?3",
                    params![cutoff, MAX_RETAINED_EVENTS, pruned],
                )?;
            }
        }
    }
    Ok(())
}
