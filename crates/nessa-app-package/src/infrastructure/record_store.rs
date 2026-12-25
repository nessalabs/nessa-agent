use nessa_apps_core::record::{Expected, HeldRecord, Resume, Shelf, MAX_RECORD_BYTES};
use nessa_local_database::rusqlite::{self, params, Connection, OptionalExtension};
use nessa_types::app_identity::ExtensionAppId;

use super::installed_store::{InstalledAppStore, StoreError};
use crate::domain::record::{
    AppRecord, RecordKey, RecordPage, RecordPrefix, RecordValue, RecordWriter, MAX_RECORD_KEY_BYTES,
};

pub const MAX_PAGE_RECORDS: usize = 100;
pub const MAX_PAGE_WIRE_BYTES: usize = 56 * 1024;

const RECORD_FRAME_BYTES: usize = 160;
const MAX_FIRST_DELETIONS: u64 = 1 << 48;

const _: () = assert!(
    MAX_PAGE_WIRE_BYTES
        >= 2 * MAX_RECORD_BYTES as usize + MAX_RECORD_KEY_BYTES + RECORD_FRAME_BYTES
);

fn wire_bytes(record: &AppRecord) -> usize {
    let escaped = record
        .json
        .bytes()
        .filter(|byte| matches!(byte, b'"' | b'\\' | b'\n' | b'\r' | b'\t'))
        .count();
    record.json.len() + escaped + record.key.len() + RECORD_FRAME_BYTES
}

fn unsigned(row: &rusqlite::Row<'_>, index: usize) -> rusqlite::Result<u64> {
    let value: i64 = row.get(index)?;
    u64::try_from(value).map_err(|_| rusqlite::Error::IntegralValueOutOfRange(index, value))
}

fn signed(value: u64) -> Result<i64, StoreError> {
    i64::try_from(value).map_err(|_| StoreError::RecordsExhausted)
}

fn shelf(connection: &Connection, app: &ExtensionAppId) -> Result<Option<Shelf>, StoreError> {
    let installed: bool = connection.query_row(
        "SELECT EXISTS (SELECT 1 FROM installed_apps WHERE app_id = ?1)",
        [app.as_str()],
        |row| row.get(0),
    )?;
    if !installed {
        return Err(StoreError::NotInstalled);
    }
    Ok(connection
        .query_row(
            "SELECT revision, deletions, records, bytes FROM installed_app_shelves
             WHERE app_id = ?1",
            [app.as_str()],
            |row| {
                Ok(Shelf {
                    revision: unsigned(row, 0)?,
                    deletions: unsigned(row, 1)?,
                    records: row.get(2)?,
                    bytes: unsigned(row, 3)?,
                })
            },
        )
        .optional()?)
}

fn begun(connection: &Connection) -> Result<Shelf, StoreError> {
    let deletions = connection.query_row(
        "SELECT abs(random() % ?1)",
        [signed(MAX_FIRST_DELETIONS)?],
        |row| unsigned(row, 0),
    )?;
    Ok(Shelf::begun(deletions))
}

fn held(
    connection: &Connection,
    app: &ExtensionAppId,
    key: &RecordKey,
) -> Result<Option<HeldRecord>, StoreError> {
    Ok(connection
        .query_row(
            "SELECT revision, length(CAST(value AS BLOB)) FROM installed_app_records
             WHERE app_id = ?1 AND key = ?2",
            params![app.as_str(), key.as_str()],
            |row| {
                Ok(HeldRecord {
                    revision: unsigned(row, 0)?,
                    bytes: row.get(1)?,
                })
            },
        )
        .optional()?)
}

fn keep(connection: &Connection, app: &ExtensionAppId, shelf: Shelf) -> Result<(), StoreError> {
    connection.execute(
        "INSERT INTO installed_app_shelves (app_id, revision, deletions, records, bytes)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(app_id) DO UPDATE SET revision = excluded.revision,
             deletions = excluded.deletions, records = excluded.records, bytes = excluded.bytes",
        params![
            app.as_str(),
            signed(shelf.revision)?,
            signed(shelf.deletions)?,
            shelf.records,
            signed(shelf.bytes)?
        ],
    )?;
    Ok(())
}

fn record(row: &rusqlite::Row<'_>) -> rusqlite::Result<AppRecord> {
    let chat: Option<String> = row.get(3)?;
    Ok(AppRecord {
        key: row.get(0)?,
        json: row.get(1)?,
        revision: unsigned(row, 2)?,
        writer: chat.map_or(RecordWriter::App, |chat| RecordWriter::Agent { chat }),
    })
}

impl InstalledAppStore {
    pub fn write_record(
        &mut self,
        app: &ExtensionAppId,
        key: &RecordKey,
        value: &RecordValue,
        expected: Expected,
        writer: &RecordWriter,
    ) -> Result<u64, StoreError> {
        let transaction = self.connection.transaction()?;
        let shelf = match shelf(&transaction, app)? {
            Some(shelf) => shelf,
            None => begun(&transaction)?,
        };
        let next = shelf
            .write(held(&transaction, app, key)?, expected, value.bytes())
            .map_err(StoreError::Record)?;
        let chat = match writer {
            RecordWriter::App => None,
            RecordWriter::Agent { chat } => Some(chat.as_str()),
        };
        transaction.execute(
            "INSERT INTO installed_app_records (app_id, key, value, revision, chat)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(app_id, key) DO UPDATE SET value = excluded.value,
                 revision = excluded.revision, chat = excluded.chat",
            params![
                app.as_str(),
                key.as_str(),
                value.as_str(),
                signed(next.revision)?,
                chat
            ],
        )?;
        keep(&transaction, app, next)?;
        transaction.commit()?;
        Ok(next.revision)
    }

    pub fn delete_record(
        &mut self,
        app: &ExtensionAppId,
        key: &RecordKey,
        expected: Expected,
    ) -> Result<Option<u64>, StoreError> {
        let transaction = self.connection.transaction()?;
        let held = held(&transaction, app, key)?;
        let next = shelf(&transaction, app)?
            .unwrap_or_default()
            .delete(held, expected)
            .map_err(StoreError::Record)?;
        let (Some(next), Some(held)) = (next, held) else {
            return Ok(None);
        };
        transaction.execute(
            "DELETE FROM installed_app_records WHERE app_id = ?1 AND key = ?2",
            params![app.as_str(), key.as_str()],
        )?;
        keep(&transaction, app, next)?;
        transaction.commit()?;
        Ok(Some(held.revision))
    }

    pub fn record(
        &self,
        app: &ExtensionAppId,
        key: &RecordKey,
    ) -> Result<Option<AppRecord>, StoreError> {
        Ok(self
            .connection
            .query_row(
                "SELECT key, value, revision, chat FROM installed_app_records
                 WHERE app_id = ?1 AND key = ?2",
                params![app.as_str(), key.as_str()],
                record,
            )
            .optional()?)
    }

    pub fn records(
        &mut self,
        app: &ExtensionAppId,
        prefix: &RecordPrefix,
        cursor: Option<nessa_apps_core::record::Cursor>,
    ) -> Result<RecordPage, StoreError> {
        let transaction = self.connection.transaction()?;
        let shelf = shelf(&transaction, app)?.unwrap_or_default();
        let (after, restarted) = match shelf.resume(cursor) {
            Resume::After(revision) => (revision, false),
            Resume::Restart => (0, true),
        };
        let mut records = Vec::new();
        let mut bytes = 0;
        let mut more = false;
        {
            let mut query = transaction.prepare(
                "SELECT key, value, revision, chat FROM installed_app_records
                 WHERE app_id = ?1 AND revision > ?2 AND substr(key, 1, ?3) = ?4
                 ORDER BY revision",
            )?;
            let mut rows = query.query(params![
                app.as_str(),
                signed(after)?,
                prefix.as_str().len() as i64,
                prefix.as_str()
            ])?;
            while let Some(row) = rows.next()? {
                let found = record(row)?;
                let wide = wire_bytes(&found);
                if records.len() == MAX_PAGE_RECORDS || bytes + wide > MAX_PAGE_WIRE_BYTES {
                    more = true;
                    break;
                }
                bytes += wide;
                records.push(found);
            }
        }
        let reached = match records.last() {
            Some(last) if more => last.revision,
            _ => shelf.revision,
        };
        Ok(RecordPage {
            records,
            cursor: shelf.cursor_at(reached),
            more,
            restarted,
        })
    }
}
