use std::fmt;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PostgresError {
    Unavailable(String),
    SchemaMismatch {
        schema: String,
        component: &'static str,
        found: i32,
        expected: i32,
    },
    Invalid(String),
}

impl fmt::Display for PostgresError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable(detail) => write!(formatter, "postgres unavailable: {detail}"),
            Self::SchemaMismatch {
                schema,
                component,
                found,
                expected,
            } => write!(
                formatter,
                "schema {schema} holds {component} version {found}, this build needs {expected}; recreate the deployment explicitly"
            ),
            Self::Invalid(detail) => write!(formatter, "invalid postgres configuration: {detail}"),
        }
    }
}

impl std::error::Error for PostgresError {}

pub(crate) fn detail(error: &tokio_postgres::Error) -> String {
    match error.as_db_error() {
        Some(database) => format!("{}: {}", database.code().code(), database.message()),
        None => error.to_string(),
    }
}

impl From<tokio_postgres::Error> for PostgresError {
    fn from(error: tokio_postgres::Error) -> Self {
        Self::Unavailable(detail(&error))
    }
}
