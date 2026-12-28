use std::fmt;
use tokio_postgres::error::SqlState;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PostgresError {
    Unavailable(String),
    Denied(String),
    SchemaMismatch {
        schema: String,
        component: &'static str,
        found: i32,
        expected: i32,
    },
    Upgrade {
        schema: String,
        component: &'static str,
        from: i32,
        detail: String,
    },
    Invalid(String),
}

impl fmt::Display for PostgresError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable(detail) => write!(formatter, "postgres unavailable: {detail}"),
            Self::Denied(detail) => write!(formatter, "postgres refused the role: {detail}"),
            Self::SchemaMismatch {
                schema,
                component,
                found,
                expected,
            } => write!(
                formatter,
                "schema {schema} holds {component} version {found}, this build needs {expected}; recreate the deployment explicitly"
            ),
            Self::Upgrade {
                schema,
                component,
                from,
                detail,
            } => write!(
                formatter,
                "schema {schema} could not bring {component} forward from version {from}: {detail}"
            ),
            Self::Invalid(detail) => write!(formatter, "invalid postgres configuration: {detail}"),
        }
    }
}

impl std::error::Error for PostgresError {}

pub(crate) fn detail(error: &tokio_postgres::Error) -> String {
    match error.as_db_error() {
        Some(database) => format!(
            "{error}: {} ({})",
            database.message(),
            database.code().code()
        ),
        None => error.to_string(),
    }
}

impl PostgresError {
    pub(crate) fn from_step(
        schema: &str,
        component: &'static str,
        from: i32,
        error: tokio_postgres::Error,
    ) -> Self {
        let lasting = error
            .code()
            .and_then(|code| code.code().get(..2))
            .is_some_and(|class| matches!(class, "0A" | "22" | "23" | "2B" | "42" | "P0"));
        if lasting && error.code() != Some(&SqlState::INSUFFICIENT_PRIVILEGE) {
            Self::Upgrade {
                schema: schema.into(),
                component,
                from,
                detail: detail(&error),
            }
        } else {
            error.into()
        }
    }
}

impl From<tokio_postgres::Error> for PostgresError {
    fn from(error: tokio_postgres::Error) -> Self {
        let detail = detail(&error);
        if error.code() == Some(&SqlState::INSUFFICIENT_PRIVILEGE) {
            Self::Denied(detail)
        } else {
            Self::Unavailable(detail)
        }
    }
}
