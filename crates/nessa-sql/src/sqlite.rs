use crate::{
    value::{values, Value},
    Body, Dialect, Engine, Epoch, Row, SqlError, SqlSchema, ToSql, Tx,
};
use nessa_deployment::Fenced;
use nessa_local_database::rusqlite::{
    self, types::Value as SqliteValue, Connection, TransactionBehavior,
};
use std::{path::Path, sync::Mutex};

const FENCE: &str = "CREATE TABLE IF NOT EXISTS nessa_store_fence(
    singleton INTEGER PRIMARY KEY CHECK(singleton = 1),
    epoch INTEGER NOT NULL CHECK(epoch >= 0));
INSERT INTO nessa_store_fence(singleton, epoch) VALUES(1, 0) ON CONFLICT DO NOTHING;";

pub(crate) struct SqliteEngine {
    connection: Mutex<Connection>,
}

impl SqliteEngine {
    pub(crate) fn open(path: &Path, schema: SqlSchema) -> Result<Self, SqlError> {
        let stated = schema.stated()?;
        let connection = nessa_local_database::open(path, &stated).map_err(SqlError::Open)?;
        connection.execute_batch(FENCE)?;
        Ok(Self {
            connection: Mutex::new(connection),
        })
    }

    pub(crate) fn reader(path: &Path) -> Result<Self, SqlError> {
        if !path.is_file() {
            return Err(SqlError::Unavailable(format!(
                "no store at {}",
                path.display()
            )));
        }
        let connection =
            Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        Ok(Self {
            connection: Mutex::new(connection),
        })
    }

    fn connection(&self) -> Result<std::sync::MutexGuard<'_, Connection>, SqlError> {
        self.connection
            .lock()
            .map_err(|_| SqlError::Unavailable("a store write panicked".into()))
    }
}

pub(crate) fn stored_fence(path: &Path) -> Result<u64, SqlError> {
    if !path.is_file() {
        return Ok(0);
    }
    let read = || -> rusqlite::Result<i64> {
        let connection =
            Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let fenced: i64 = connection.query_row(
            "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = 'nessa_store_fence'",
            [],
            |row| row.get(0),
        )?;
        if fenced == 0 {
            return Ok(0);
        }
        connection.query_row("SELECT epoch FROM nessa_store_fence", [], |row| row.get(0))
    };
    let epoch = read().map_err(|error| match error.sqlite_error_code() {
        Some(rusqlite::ErrorCode::NotADatabase | rusqlite::ErrorCode::DatabaseCorrupt) => {
            SqlError::Open(nessa_local_database::OpenError::Unreadable(error))
        }
        _ => SqlError::from(error),
    })?;
    u64::try_from(epoch).map_err(|_| SqlError::Conversion(format!("fence {epoch}")))
}

fn fence(transaction: &rusqlite::Transaction<'_>) -> Result<u64, SqlError> {
    let fence: i64 =
        transaction.query_row("SELECT epoch FROM nessa_store_fence", [], |row| row.get(0))?;
    u64::try_from(fence).map_err(|_| SqlError::Conversion(format!("fence {fence}")))
}

impl Engine for SqliteEngine {
    fn transaction(&self, fenced: Option<Epoch>, body: Body<'_>) -> Result<(), SqlError> {
        let mut connection = self.connection()?;
        let behavior = if fenced.is_some() {
            TransactionBehavior::Immediate
        } else {
            TransactionBehavior::Deferred
        };
        let transaction = connection.transaction_with_behavior(behavior)?;
        if let Some(epoch) = fenced {
            if epoch.against(fence(&transaction)?) == Fenced::Deposed {
                return Err(SqlError::Deposed);
            }
        }
        let mut tx = SqliteTx(&transaction);
        if body(&mut tx)? {
            transaction.commit()?;
        }
        Ok(())
    }

    fn raise(&self, epoch: Epoch) -> Result<(), SqlError> {
        let mut connection = self.connection()?;
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mine = i64::try_from(epoch.get())
            .map_err(|_| SqlError::Invalid("epoch does not fit a stored integer".into()))?;
        if epoch.against(fence(&transaction)?) == Fenced::Deposed {
            return Err(SqlError::Deposed);
        }
        transaction.execute("UPDATE nessa_store_fence SET epoch = ?1", [mine])?;
        transaction.commit()?;
        Ok(())
    }

    fn dialect(&self) -> Dialect {
        Dialect::Sqlite
    }
}

struct SqliteTx<'a>(&'a rusqlite::Transaction<'a>);

fn bound(params: &[&dyn ToSql]) -> Result<Vec<SqliteValue>, SqlError> {
    Ok(values(params)?
        .into_iter()
        .map(|value| match value {
            Value::Null => SqliteValue::Null,
            Value::Integer(number) => SqliteValue::Integer(number),
            Value::Real(number) => SqliteValue::Real(number),
            Value::Text(text) => SqliteValue::Text(text),
            Value::Blob(bytes) => SqliteValue::Blob(bytes),
        })
        .collect())
}

impl Tx for SqliteTx<'_> {
    fn execute(&mut self, sql: &str, params: &[&dyn ToSql]) -> Result<u64, SqlError> {
        let params = bound(params)?;
        let mut statement = self.0.prepare(sql)?;
        let changed = statement.execute(rusqlite::params_from_iter(params))?;
        Ok(changed as u64)
    }

    fn query(&mut self, sql: &str, params: &[&dyn ToSql]) -> Result<Vec<Row>, SqlError> {
        let params = bound(params)?;
        let mut statement = self.0.prepare(sql)?;
        let columns = statement.column_count();
        let mut rows = statement.query(rusqlite::params_from_iter(params))?;
        let mut found = Vec::new();
        while let Some(row) = rows.next()? {
            let mut values = Vec::with_capacity(columns);
            for index in 0..columns {
                values.push(match row.get::<_, SqliteValue>(index)? {
                    SqliteValue::Null => Value::Null,
                    SqliteValue::Integer(number) => Value::Integer(number),
                    SqliteValue::Real(number) => Value::Real(number),
                    SqliteValue::Text(text) => Value::Text(text),
                    SqliteValue::Blob(bytes) => Value::Blob(bytes),
                });
            }
            found.push(Row(values));
        }
        Ok(found)
    }

    fn execute_batch(&mut self, sql: &str) -> Result<(), SqlError> {
        self.0.execute_batch(sql)?;
        Ok(())
    }

    fn dialect(&self) -> Dialect {
        Dialect::Sqlite
    }
}
