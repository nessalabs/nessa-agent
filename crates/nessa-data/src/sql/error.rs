use std::fmt;

#[derive(Debug)]
pub enum SqlError {
    Open(crate::local::OpenError),
    Unavailable(String),
    Deposed,
    Unopened,
    NotFound,
    Constraint(String),
    Conversion(String),
    SchemaMismatch { found: i64, expected: u32 },
    Upgrade { from: u32, detail: String },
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
            Self::Upgrade { from, detail } => write!(
                formatter,
                "store could not be upgraded from schema version {from}: {detail}"
            ),
            Self::Invalid(detail) => write!(formatter, "invalid store use: {detail}"),
        }
    }
}

impl std::error::Error for SqlError {}

impl From<crate::local::rusqlite::Error> for SqlError {
    fn from(error: crate::local::rusqlite::Error) -> Self {
        use crate::local::rusqlite::{Error, ErrorCode};
        match &error {
            Error::QueryReturnedNoRows => Self::NotFound,
            Error::SqliteFailure(failure, _) if failure.code == ErrorCode::ConstraintViolation => {
                Self::Constraint(error.to_string())
            }
            Error::FromSqlConversionFailure(..) | Error::InvalidColumnType(..) => {
                Self::Conversion(error.to_string())
            }
            _ => Self::Unavailable(error.to_string()),
        }
    }
}

impl From<crate::local::OpenError> for SqlError {
    fn from(error: crate::local::OpenError) -> Self {
        match error {
            crate::local::OpenError::Refused => Self::Deposed,
            error => Self::Open(error),
        }
    }
}

#[cfg(feature = "postgres")]
impl From<tokio_postgres::Error> for SqlError {
    fn from(error: tokio_postgres::Error) -> Self {
        match error.code() {
            Some(code) if code.code().starts_with("23") || code.code() == "P0001" => {
                Self::Constraint(error.to_string())
            }
            _ => Self::Unavailable(error.to_string()),
        }
    }
}

#[cfg(feature = "postgres")]
impl From<nessa_postgres::PostgresError> for SqlError {
    fn from(error: nessa_postgres::PostgresError) -> Self {
        match error {
            nessa_postgres::PostgresError::SchemaMismatch {
                found, expected, ..
            } => Self::SchemaMismatch {
                found: i64::from(found),
                expected: u32::try_from(expected).unwrap_or(0),
            },
            nessa_postgres::PostgresError::Upgrade { from, detail, .. } => Self::Upgrade {
                from: u32::try_from(from).unwrap_or(0),
                detail,
            },
            other => Self::Unavailable(other.to_string()),
        }
    }
}
