#[cfg(feature = "encryption")]
mod encryption;
#[cfg(feature = "encryption")]
pub use encryption::{open_encrypted, DatabaseKey};

use rusqlite::{Connection, OpenFlags, TransactionBehavior};
use std::{
    borrow::Cow,
    fmt, io,
    path::Path,
    sync::{Arc, Once},
};

pub use rusqlite;

type SchemaValidation = fn(&Connection) -> Result<(), OpenError>;
type Admit = dyn Fn(&Connection) -> Result<(), OpenError> + Send + Sync;

#[derive(Clone)]
struct Admission(Arc<Admit>);
impl fmt::Debug for Admission {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str("Admission")
    }
}

#[derive(Clone, Debug)]
pub struct Schema {
    version: u32,
    definition: &'static str,
    upgrades: Cow<'static, [Upgrade]>,
    first_kept: Option<u32>,
    validate: Option<SchemaValidation>,
    admit: Option<Admission>,
}
impl Schema {
    pub fn new(definition: &'static str) -> Result<Self, OpenError> {
        Ok(Self {
            version: stated_version(definition).ok_or(OpenError::UnversionedSchema)?,
            definition,
            upgrades: Cow::Borrowed(&[]),
            first_kept: None,
            validate: None,
            admit: None,
        })
    }
    pub fn with_upgrades(
        self,
        upgrades: impl Into<Cow<'static, [Upgrade]>>,
    ) -> Result<Self, OpenError> {
        let upgrades = upgrades.into();
        let mut next = upgrades.first().map(|upgrade| upgrade.from);
        for upgrade in upgrades.iter() {
            let reached = stated_version(upgrade.statements);
            if Some(upgrade.from) != next || reached != upgrade.from.checked_add(1) {
                return Err(OpenError::UnversionedSchema);
            }
            next = reached;
        }
        if next.is_some_and(|reached| reached != self.version) {
            return Err(OpenError::UnversionedSchema);
        }
        Ok(Self { upgrades, ..self })
    }
    pub fn starting_again_before(self, first_kept: u32) -> Result<Self, OpenError> {
        let reached = (self.upgrades.first()).map_or(self.version, |upgrade| upgrade.from);
        if first_kept != reached {
            return Err(OpenError::UnversionedSchema);
        }
        Ok(Self {
            first_kept: Some(first_kept),
            ..self
        })
    }
    pub fn starts_again(&self, found: i64) -> bool {
        (self.first_kept).is_some_and(|first| found > 0 && found < i64::from(first))
    }
    pub fn with_validation(mut self, validate: fn(&Connection) -> Result<(), OpenError>) -> Self {
        self.validate = Some(validate);
        self
    }

    pub(crate) fn with_admission(
        mut self,
        admit: impl Fn(&Connection) -> Result<(), OpenError> + Send + Sync + 'static,
    ) -> Self {
        self.admit = Some(Admission(Arc::new(admit)));
        self
    }

    fn admit(&self, connection: &Connection) -> Result<(), OpenError> {
        match &self.admit {
            Some(Admission(admit)) => admit(connection),
            None => Ok(()),
        }
    }

    pub fn version(&self) -> u32 {
        self.version
    }
    fn upgrades_from(&self, found: i64) -> Option<&[Upgrade]> {
        let first = self
            .upgrades
            .iter()
            .position(|upgrade| i64::from(upgrade.from) == found)?;
        Some(&self.upgrades[first..])
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Upgrade {
    from: u32,
    statements: &'static str,
}
impl Upgrade {
    pub const fn new(from: u32, statements: &'static str) -> Self {
        Self { from, statements }
    }
}

fn stated_version(statements: &str) -> Option<u32> {
    let mut versions = statements.lines().filter_map(|line| {
        line.trim_matches(|character: char| character.is_ascii_whitespace())
            .strip_prefix("PRAGMA user_version = ")?
            .strip_suffix(';')
    });
    let digits = |version: &str| version.bytes().all(|byte| byte.is_ascii_digit());
    match (
        versions
            .next()
            .filter(|version| digits(version))
            .map(str::parse::<u32>),
        versions.next(),
    ) {
        (Some(Ok(version)), None) if version > 0 => Some(version),
        _ => None,
    }
}

#[derive(Debug)]
pub enum OpenError {
    Directory(io::Error),
    File(io::Error),
    Database(rusqlite::Error),
    ConfigurationAfterCommit {
        version: u32,
        cause: rusqlite::Error,
    },
    Unreadable(rusqlite::Error),
    Damaged(String),
    Version {
        found: i64,
        expected: u32,
    },
    Upgrade {
        from: u32,
        cause: rusqlite::Error,
    },
    Refused,
    UnversionedSchema,
}
impl fmt::Display for OpenError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Directory(error) => write!(output, "database directory: {error}"),
            Self::File(error) => write!(output, "database file: {error}"),
            Self::Database(error) => write!(output, "database: {error}"),
            Self::ConfigurationAfterCommit { version, cause } => write!(
                output, "database schema version {version} committed; journal configuration failed: {cause}"
            ),
            Self::Unreadable(error) => write!(output, "not a readable database: {error}"),
            Self::Damaged(problem) => write!(output, "damaged database: {problem}"),
            Self::Version { found, expected } => write!(
                output,
                "database is at schema version {found}, and this build reads only {expected}"
            ),
            Self::Upgrade { from, cause } => write!(
                output,
                "database could not be upgraded from schema version {from}: {cause}"
            ),
            Self::Refused => output.write_str("the store refused this opener"),
            Self::UnversionedSchema => output.write_str(
                "a schema must state one version above 0, as `PRAGMA user_version = N;`, \
                 and its upgrades must step one version at a time up to it",
            ),
        }
    }
}
impl std::error::Error for OpenError {}
impl From<rusqlite::Error> for OpenError {
    fn from(error: rusqlite::Error) -> Self {
        match error.sqlite_error_code() {
            Some(rusqlite::ErrorCode::NotADatabase | rusqlite::ErrorCode::DatabaseCorrupt) => {
                Self::Unreadable(error)
            }
            _ => Self::Database(error),
        }
    }
}

enum Accepted<'a> {
    Current,
    Older(&'a [Upgrade]),
    Empty,
}

fn accepted<'a>(connection: &Connection, schema: &'a Schema) -> Result<Accepted<'a>, OpenError> {
    let found: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if found == i64::from(schema.version) {
        return Ok(Accepted::Current);
    }
    if let Some(upgrades) = schema.upgrades_from(found) {
        return Ok(Accepted::Older(upgrades));
    }
    let tables: u32 =
        connection.query_row("SELECT count(*) FROM sqlite_schema", [], |row| row.get(0))?;
    if found != 0 || tables != 0 {
        return Err(OpenError::Version {
            found,
            expected: schema.version,
        });
    }
    Ok(Accepted::Empty)
}

pub fn open(path: &Path, schema: &Schema) -> Result<Connection, OpenError> {
    open_mode(
        path,
        schema,
        nessa_local_storage::OpenMode::OpenOrCreate,
        None,
    )
}

pub fn open_existing(path: &Path, schema: &Schema) -> Result<Connection, OpenError> {
    open_mode(path, schema, nessa_local_storage::OpenMode::ReadWrite, None)
}

pub fn open_current(path: &Path, schema: &Schema) -> Result<Connection, OpenError> {
    open_with_policy(
        path,
        schema,
        nessa_local_storage::OpenMode::ReadWrite,
        None,
        true,
    )
}

fn open_mode(
    path: &Path,
    schema: &Schema,
    mode: nessa_local_storage::OpenMode,
    key: Option<&str>,
) -> Result<Connection, OpenError> {
    open_with_policy(path, schema, mode, key, false)
}

pub(crate) fn start_sqlite() {
    static STARTED: Once = Once::new();
    STARTED.call_once(|| drop(Connection::open_in_memory()));
}

fn open_with_policy(
    path: &Path,
    schema: &Schema,
    mode: nessa_local_storage::OpenMode,
    key: Option<&str>,
    current_only: bool,
) -> Result<Connection, OpenError> {
    let directory = path
        .parent()
        .ok_or_else(|| OpenError::Directory(io::ErrorKind::NotFound.into()))?;
    nessa_local_storage::verify_directory(directory).map_err(OpenError::Directory)?;
    drop(nessa_local_storage::open(path, mode).map_err(OpenError::File)?);
    start_sqlite();
    let mut connection = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    #[cfg(feature = "encryption")]
    if let Some(key) = key {
        encryption::apply_key(&connection, key)?;
    }
    #[cfg(not(feature = "encryption"))]
    let _ = key;
    connection.pragma_update(None, "foreign_keys", true)?;
    connection.pragma_update(None, "secure_delete", true)?;
    connection.pragma_update(None, "synchronous", "EXTRA")?;
    connection.pragma_update(None, "fullfsync", true)?;
    if current_only {
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Deferred)?;
        let found: i64 = transaction.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if found != i64::from(schema.version) {
            return Err(OpenError::Version {
                found,
                expected: schema.version,
            });
        }
        let problem: String =
            transaction.query_row("PRAGMA quick_check(1)", [], |row| row.get(0))?;
        if problem != "ok" {
            return Err(OpenError::Damaged(problem));
        }
        if let Some(validate) = schema.validate {
            validate(&transaction)?;
        }
        transaction.commit()?;
        return Ok(connection);
    }
    accepted(&connection, schema)?;
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let upgrades = match accepted(&transaction, schema)? {
        Accepted::Empty => None,
        Accepted::Current => Some(&[][..]),
        Accepted::Older(upgrades) => Some(upgrades),
    };
    if let Some(upgrades) = upgrades {
        let problem: String =
            transaction.query_row("PRAGMA quick_check(1)", [], |row| row.get(0))?;
        if problem != "ok" {
            return Err(OpenError::Damaged(problem));
        }
        schema.admit(&transaction)?;
        if upgrades.is_empty() {
            if let Some(validate) = schema.validate {
                validate(&transaction)?;
            }
            transaction.commit()?;
            connection.pragma_update_and_check(None, "journal_mode", "DELETE", |_| Ok(()))?;
            return Ok(connection);
        }
        for upgrade in upgrades {
            let failed = |cause| OpenError::Upgrade {
                from: upgrade.from,
                cause,
            };
            transaction
                .execute_batch(upgrade.statements)
                .map_err(failed)?;
            let reached: i64 = transaction
                .pragma_query_value(None, "user_version", |row| row.get(0))
                .map_err(failed)?;
            if reached != i64::from(upgrade.from) + 1 {
                return Err(OpenError::Version {
                    found: reached,
                    expected: schema.version,
                });
            }
        }
        if let Some(validate) = schema.validate {
            validate(&transaction)?;
        }
        transaction.commit()?;
        connection
            .pragma_update_and_check(None, "journal_mode", "DELETE", |_| Ok(()))
            .map_err(|cause| OpenError::ConfigurationAfterCommit {
                version: schema.version(),
                cause,
            })?;
        return Ok(connection);
    }
    schema.admit(&transaction)?;
    transaction.execute_batch(schema.definition)?;
    let applied: i64 = transaction.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if applied != i64::from(schema.version) {
        return Err(OpenError::Version {
            found: applied,
            expected: schema.version,
        });
    }
    if let Some(validate) = schema.validate {
        validate(&transaction)?;
    }
    transaction.commit()?;
    connection
        .pragma_update_and_check(None, "journal_mode", "DELETE", |_| Ok(()))
        .map_err(|cause| OpenError::ConfigurationAfterCommit {
            version: schema.version(),
            cause,
        })?;
    Ok(connection)
}
