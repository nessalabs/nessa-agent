use super::{
    value::{values, Value},
    Access, Body, Dialect, Engine, Epoch, Row, SqlError, SqlSchema, ToSql, Tx,
};
use crate::local::rusqlite::{self, types::Value as SqliteValue, Connection, TransactionBehavior};
use crate::local::OpenError;
use nessa_deployment::Fenced;
use std::{
    io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard},
};

const FENCE: &str = "CREATE TABLE IF NOT EXISTS nessa_store_fence(
    singleton INTEGER PRIMARY KEY CHECK(singleton = 1),
    epoch INTEGER NOT NULL CHECK(epoch >= 0));
INSERT INTO nessa_store_fence(singleton, epoch) VALUES(1, 0) ON CONFLICT DO NOTHING;";

#[derive(Clone)]
pub(crate) enum Key {
    None,
    #[cfg(feature = "encryption")]
    Held(Arc<crate::local::DatabaseKey>),
}

impl Key {
    fn unlock(&self, _connection: &Connection) -> Result<(), SqlError> {
        match self {
            Self::None => Ok(()),
            #[cfg(feature = "encryption")]
            Self::Held(key) => Ok(crate::local::unlock(_connection, key)?),
        }
    }

    fn open(&self, path: &Path, schema: &crate::local::Schema) -> Result<Connection, SqlError> {
        Ok(match self {
            Self::None => crate::local::open(path, schema)?,
            #[cfg(feature = "encryption")]
            Self::Held(key) => crate::local::open_encrypted(path, schema, key)?,
        })
    }
}

pub(crate) struct SqliteEngine {
    connection: Mutex<Connection>,
    path: PathBuf,
    version: u32,
    key: Key,
}

pub(crate) struct SqliteReader {
    path: PathBuf,
    version: u32,
    key: Key,
}

const READ_ONLY: &str = "a read-only handle does not write";

impl SqliteReader {
    pub(crate) fn new(path: &Path, schema: SqlSchema) -> Result<Self, SqlError> {
        Ok(Self::at(path, schema.stated()?.version(), Key::None))
    }

    fn at(path: &Path, version: u32, key: Key) -> Self {
        Self {
            path: path.to_path_buf(),
            version,
            key,
        }
    }

    #[cfg(not(unix))]
    fn resolved(&self) -> io::Result<PathBuf> {
        Ok(self.path.clone())
    }

    #[cfg(unix)]
    fn resolved(&self) -> io::Result<PathBuf> {
        match (self.path.parent(), self.path.file_name()) {
            (Some(folder), Some(name)) if !folder.as_os_str().is_empty() => {
                Ok(folder.canonicalize()?.join(name))
            }
            _ => Ok(self.path.clone()),
        }
    }

    fn connection(&self) -> Result<Connection, SqlError> {
        let opened = self.resolved().and_then(|path| {
            nessa_local_storage::open(&path, nessa_local_storage::OpenMode::ReadNonblocking)
                .map(|_| path)
        });
        let path = match opened {
            Ok(path) => path,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Err(SqlError::Unopened)
            }
            Err(error) => return Err(SqlError::Unavailable(error.to_string())),
        };
        let connection = Connection::open_with_flags(
            &path,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NOFOLLOW,
        )?;
        self.key.unlock(&connection)?;
        Ok(connection)
    }

    fn opened(&self, transaction: &rusqlite::Transaction<'_>) -> Result<(), SqlError> {
        let fenced: i64 = transaction.query_row(
            "SELECT count(*) FROM sqlite_schema WHERE type = 'table' AND name = 'nessa_store_fence'",
            [],
            |row| row.get(0),
        )?;
        if fenced == 0 {
            return Err(SqlError::Unopened);
        }
        let found: i64 = transaction.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if found != i64::from(self.version) {
            return Err(SqlError::SchemaMismatch {
                found,
                expected: self.version,
            });
        }
        Ok(())
    }
}

impl Engine for SqliteReader {
    fn transaction(&self, access: Access, body: Body<'_>) -> Result<(), SqlError> {
        if matches!(access, Access::Fenced(_)) {
            return Err(SqlError::Invalid(READ_ONLY.into()));
        }
        let mut connection = self.connection()?;
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Deferred)?;
        self.opened(&transaction)?;
        let mut tx = SqliteTx(&transaction, true);
        body(&mut tx)?;
        Ok(())
    }

    fn raise(&self, _: Epoch) -> Result<(), SqlError> {
        Err(SqlError::Invalid(READ_ONLY.into()))
    }

    fn dialect(&self) -> Dialect {
        Dialect::Sqlite
    }

    fn reader(&self) -> Arc<dyn Engine> {
        Arc::new(Self::at(&self.path, self.version, self.key.clone()))
    }
}

impl SqliteEngine {
    pub(crate) fn open(
        path: &Path,
        schema: SqlSchema,
        epoch: Epoch,
        key: Key,
    ) -> Result<Self, SqlError> {
        let stated = schema.stated()?.with_validation(move |file| {
            let held = fence_in(file)?;
            if held.is_some_and(|held| epoch.against(held) == Fenced::Deposed) {
                return Err(OpenError::Refused);
            }
            Ok(())
        });
        let connection = key.open(path, &stated)?;
        connection.execute_batch(FENCE)?;
        let engine = Self {
            connection: Mutex::new(connection),
            path: path.to_path_buf(),
            version: stated.version(),
            key,
        };
        engine.raise(epoch)?;
        Ok(engine)
    }

    fn connection(&self) -> Result<MutexGuard<'_, Connection>, SqlError> {
        self.connection
            .lock()
            .map_err(|_| SqlError::Unavailable("a store write panicked".into()))
    }
}

fn fence_in(connection: &Connection) -> rusqlite::Result<Option<u64>> {
    let fenced: i64 = connection.query_row(
        "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = 'nessa_store_fence'",
        [],
        |row| row.get(0),
    )?;
    if fenced == 0 {
        return Ok(None);
    }
    let held: i64 =
        connection.query_row("SELECT epoch FROM nessa_store_fence", [], |row| row.get(0))?;
    u64::try_from(held)
        .map(Some)
        .map_err(|_| rusqlite::Error::IntegralValueOutOfRange(0, held))
}

pub(crate) fn stored_fence(path: &Path) -> Result<u64, SqlError> {
    if !path.is_file() {
        return Ok(0);
    }
    let read = || -> rusqlite::Result<Option<u64>> {
        let connection =
            Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE)?;
        fence_in(&connection)
    };
    let held = read().map_err(|error| match error.sqlite_error_code() {
        Some(rusqlite::ErrorCode::NotADatabase | rusqlite::ErrorCode::DatabaseCorrupt) => {
            SqlError::Open(OpenError::Unreadable(error))
        }
        _ => SqlError::from(error),
    })?;
    Ok(held.unwrap_or(0))
}

fn fence(transaction: &rusqlite::Transaction<'_>) -> Result<u64, SqlError> {
    let fence: i64 =
        transaction.query_row("SELECT epoch FROM nessa_store_fence", [], |row| row.get(0))?;
    u64::try_from(fence).map_err(|_| SqlError::Conversion(format!("fence {fence}")))
}

impl Engine for SqliteEngine {
    fn transaction(&self, access: Access, body: Body<'_>) -> Result<(), SqlError> {
        let mut connection = self.connection()?;
        let behavior = if matches!(access, Access::Fenced(_)) {
            TransactionBehavior::Immediate
        } else {
            TransactionBehavior::Deferred
        };
        let transaction = connection.transaction_with_behavior(behavior)?;
        if let Access::Fenced(epoch) = access {
            if epoch.against(fence(&transaction)?) == Fenced::Deposed && !super::fence_off() {
                return Err(SqlError::Deposed);
            }
        }
        let mut tx = SqliteTx(&transaction, false);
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

    fn reader(&self) -> Arc<dyn Engine> {
        Arc::new(SqliteReader::at(&self.path, self.version, self.key.clone()))
    }
}

struct SqliteTx<'a>(&'a rusqlite::Transaction<'a>, bool);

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
        if self.1 {
            return Err(SqlError::Invalid(READ_ONLY.into()));
        }
        let params = bound(params)?;
        let mut statement = self.0.prepare(sql)?;
        let changed = statement.execute(rusqlite::params_from_iter(params))?;
        Ok(changed as u64)
    }

    fn query(&mut self, sql: &str, params: &[&dyn ToSql]) -> Result<Vec<Row>, SqlError> {
        if self.1 {
            super::selects(sql)?;
        }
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
        if self.1 {
            return Err(SqlError::Invalid(READ_ONLY.into()));
        }
        self.0.execute_batch(sql)?;
        Ok(())
    }

    fn dialect(&self) -> Dialect {
        Dialect::Sqlite
    }
}
