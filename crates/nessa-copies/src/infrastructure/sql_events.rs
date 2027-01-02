use super::{CopyEvent, SqlCopies, StoreProblem, MAX_EVENTS_PAGE};
use nessa_data::params;

impl SqlCopies {
    pub async fn events_page(
        &self,
        account: &str,
        after_seq: i64,
        limit: usize,
        include_unattributed_admin: bool,
    ) -> Result<Vec<CopyEvent>, StoreProblem> {
        let account = account.to_owned();
        let limit = limit.clamp(1, MAX_EVENTS_PAGE) as i64;
        self.run(move |store| {
            store.read(|tx| {
                let sql = if include_unattributed_admin {
                    "SELECT account, artifact, was, became, cause, principal, at, asked
                     FROM events
                     WHERE (account = ? OR account IS NULL) AND seq > ?
                     ORDER BY seq
                     LIMIT ?"
                } else {
                    "SELECT account, artifact, was, became, cause, principal, at, asked
                     FROM events
                     WHERE account = ? AND seq > ?
                     ORDER BY seq
                     LIMIT ?"
                };
                let rows = tx.query(sql, params![account, after_seq, limit])?;
                rows.iter()
                    .map(|row| {
                        Ok(CopyEvent {
                            account: row.get(0)?,
                            artifact: row.get(1)?,
                            before: row.get(2)?,
                            after: row.get(3)?,
                            cause: row.get(4)?,
                            principal: row.get(5)?,
                            at_ms: row.get(6)?,
                            asked: row.get(7)?,
                        })
                    })
                    .collect()
            })
        })
        .await
    }
}
