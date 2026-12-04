use std::fmt;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PostgresError {
    /// The database could not be reached, or a statement failed.
    Unavailable(String),
    /// A schema was made by a different version of this code. Hosted stores
    /// refuse to start rather than guess (contract 9); recreating is an
    /// explicit operator step.
    SchemaMismatch {
        schema: String,
        component: &'static str,
        found: i32,
        expected: i32,
    },
    /// The configuration cannot name a valid connection or schema.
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

impl From<tokio_postgres::Error> for PostgresError {
    fn from(error: tokio_postgres::Error) -> Self {
        Self::Unavailable(error.to_string())
    }
}
