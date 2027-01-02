use super::{record_fits, JournalOpenError, Record, State, StoredRecord};
use nessa_auth_ports::application::ports::AccessError;
use nessa_data::{params, Dialect, SqlError, SqlStore};
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Standing {
    Current,
    Unsettled,
    Deposed,
}

impl State {
    pub(super) fn replay(
        journal: SqlStore,
        max_journal_bytes: u64,
    ) -> Result<Self, JournalOpenError> {
        use JournalOpenError::{Unavailable, Unreadable};
        if max_journal_bytes == 0 {
            return Err(Unavailable);
        }
        let rows: Vec<(u64, String)> = journal
            .read(|tx| {
                let length = match tx.dialect() {
                    Dialect::Sqlite => "length(CAST(record AS BLOB))",
                    Dialect::Postgres => "octet_length(record)",
                };
                let sizes = tx.query_one(
                    &format!(
                        "SELECT CAST(coalesce(sum({length} + 1), 0) AS BIGINT), \
                         CAST(coalesce(max({length}), 0) AS BIGINT) FROM records"
                    ),
                    params![],
                )?;
                let (total, largest): (i64, i64) = (sizes.get(0)?, sizes.get(1)?);
                if u64::try_from(total).map_or(true, |total| total > max_journal_bytes) {
                    return Ok(Err("larger than a journal may grow"));
                }
                if !u64::try_from(largest).is_ok_and(record_fits) {
                    return Ok(Err("holds a record longer than a record may be"));
                }
                tx.query(
                    "SELECT sequence, record FROM records ORDER BY sequence",
                    params![],
                )?
                .into_iter()
                .map(|row| Ok((row.get::<u64>(0)?, row.get::<String>(1)?)))
                .collect::<Result<Vec<_>, SqlError>>()
                .map(Ok)
            })
            .map_err(JournalOpenError::from)?
            .map_err(|problem| Unreadable {
                line: None,
                problem,
            })?;
        let mut state = State {
            sessions: BTreeMap::new(),
            login_replacements: BTreeMap::new(),
            sequence: 0,
            journal: None,
            journal_bytes: 0,
            max_journal_bytes,
            standing: Standing::Current,
        };
        for (sequence, line) in rows {
            let unreadable = |problem| Unreadable {
                line: Some(sequence),
                problem,
            };
            if !record_fits(line.len() as u64) {
                return Err(unreadable("is longer than a record may be"));
            }
            state.journal_bytes += line.len() as u64 + 1;
            if state.journal_bytes > max_journal_bytes {
                return Err(Unreadable {
                    line: None,
                    problem: "larger than a journal may grow",
                });
            }
            let record: StoredRecord =
                serde_json::from_str(&line).map_err(|_| unreadable("is not a journal record"))?;
            let record = Record::stored(sequence, record)
                .map_err(|_| unreadable("holds a value that is not valid"))?;
            state
                .apply(&record)
                .map_err(|_| unreadable("is not a legal next step"))?;
        }
        state.journal = Some(journal);
        Ok(state)
    }

    pub(super) fn settle(&mut self) -> Result<(), AccessError> {
        match (self.standing, &self.journal) {
            (Standing::Current, _) => Ok(()),
            (Standing::Unsettled, Some(journal)) => {
                *self =
                    Self::replay(journal.clone(), self.max_journal_bytes).map_err(|error| {
                        tracing::warn!(
                            %error,
                            "browser session store: what a failed write left could not be read; sign-in stays off until it can"
                        );
                        AccessError::Unavailable
                    })?;
                tracing::info!("browser session store: read again after a failed write");
                Ok(())
            }
            (Standing::Unsettled | Standing::Deposed, _) => Err(AccessError::Unavailable),
        }
    }
}
