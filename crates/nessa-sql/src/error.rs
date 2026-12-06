use std::fmt;

#[derive(Debug)]
pub enum SqlError {
    Open(nessa_local_database::OpenError),
    Unavailable(String),
    Deposed,
    Unopened,
    NotFound,
    Constraint(String),
    Conversion(String),
    SchemaMismatch { found: i64, expected: u32 },
    Invalid(String),
}

impl fmt::Display for SqlError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Open(error) => write!(formatter, "store could not be opened: {error}"),
            Self::Unavailable(detail) => write!(formatter, "store unavailable: {detail}"),
            Self::Deposed => formatter.write_str("a newer leader holds this store"),
            Self::Unopened => formatter.write_str("no leader has opened this store yet"),
            Self::NotFound => formatter.write_str("no row"),
            Self::Constraint(detail) => write!(formatter, "constraint refused the write: {detail}"),
            Self::Conversion(detail) => {
                write!(formatter, "stored value has the wrong type: {detail}")
            }
            Self::SchemaMismatch { found, expected } => write!(
                formatter,
                "store is at schema version {found}, and this build reads only {expected}"
            ),
            Self::Invalid(detail) => write!(formatter, "invalid store use: {detail}"),
        }
    }
}

impl std::error::Error for SqlError {}

impl SqlError {
    pub fn is_constraint(&self) -> bool {
        matches!(self, Self::Constraint(_))
    }
}

impl From<nessa_local_database::rusqlite::Error> for SqlError {
    fn from(error: nessa_local_database::rusqlite::Error) -> Self {
        use nessa_local_database::rusqlite::{Error, ErrorCode};
        match &error {
            Error::QueryReturnedNoRows => Self::NotFound,
            Error::SqliteFailure(failure, _) if failure.code == ErrorCode::ConstraintViolation => {
                Self::Constraint(error.to_string())
            }
            Error::FromSqlConversionFailure(..) | Error::InvalidColumnType(..) => {
                Self::Conversion(error.to_string())
            }
            Error::SqliteFailure(_, Some(message)) if message.starts_with("no such table") => {
                Self::Unopened
            }
            _ => Self::Unavailable(error.to_string()),
        }
    }
}

impl From<tokio_postgres::Error> for SqlError {
    fn from(error: tokio_postgres::Error) -> Self {
        match error.code() {
            Some(code) if code.code().starts_with("23") || code.code() == "P0001" => {
                Self::Constraint(error.to_string())
            }
            Some(code) if code.code() == "42P01" => Self::Unopened,
            _ => Self::Unavailable(error.to_string()),
        }
    }
}

impl From<nessa_postgres::PostgresError> for SqlError {
    fn from(error: nessa_postgres::PostgresError) -> Self {
        match error {
            nessa_postgres::PostgresError::SchemaMismatch {
                found, expected, ..
            } => Self::SchemaMismatch {
                found: i64::from(found),
                expected: u32::try_from(expected).unwrap_or(0),
            },
            other => Self::Unavailable(other.to_string()),
        }
    }
}
