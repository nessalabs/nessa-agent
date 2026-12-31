#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod copies;

pub use copies::{NotCopied, ProjectDatabases, ServerDatabases, SqliteFiles};
pub use core::{MAX_CELL_CHARS, MAX_FILTERS, MAX_SQL_BYTES, ROWS_IN_A_PART};
use nessa_databases_core as core;
use serde::{Deserialize, Serialize};
use std::time::Duration;

pub const MAX_ANSWER_BYTES: usize = 48 * 1024;
pub const PROGRAM_WORD: &str = "read-database";
pub const QUESTION_VARIABLE: &str = "NESSA_DATABASE_QUESTION";
pub const MOST_FOR_THE_PROGRAM: Duration = Duration::from_secs(15);
pub const MOST_DATABASES: usize = 50;
pub const MOST_BYTES_OF_A_COPY: u64 = 1 << 30;
pub const MOST_COLUMNS: usize = 250;
pub const MOST_TABLES: usize = 1_000;
pub const MAX_NAME_CHARS: usize = 1_024;
pub const MAX_SOURCE_CHARS: usize = 4_400;
pub const MAX_QUESTION_BYTES: usize = 96 * 1024;
pub const MOST_FOR_A_READ: Duration = Duration::from_secs(10);
pub const MAX_MESSAGE_CHARS: usize = 500;

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Secret(pub String);

impl std::fmt::Debug for Secret {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str("Secret")
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case", deny_unknown_fields)]
pub enum Question {
    Find {
        folder: String,
    },
    Tables {
        folder: String,
        database: Database,
    },
    Rows {
        folder: String,
        database: Database,
        asked: Asked,
        from: usize,
    },
    Copy {
        folder: String,
        source: String,
        to: String,
    },
    CopyServer {
        address: Secret,
        name: String,
        may_replace: bool,
        most_ms: u64,
    },
    DropServer {
        address: Secret,
        name: String,
        most_ms: u64,
    },
    PutBack {
        folder: String,
        source: String,
        from: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Engine {
    Postgres,
    Sqlite,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Database {
    pub source: String,
    pub engine: Engine,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
    pub is_here: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "by", rename_all = "snake_case", deny_unknown_fields)]
pub enum Asked {
    Table {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        schema: Option<String>,
        table: String,
        #[serde(default)]
        filters: Vec<Filter>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        order: Option<Order>,
    },
    Sql {
        sql: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Filter {
    pub column: String,
    pub test: Test,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Test {
    Is,
    IsNot,
    Contains,
    More,
    Less,
    Null,
    NotNull,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Order {
    pub column: String,
    pub sort: Sort,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sort {
    Up,
    Down,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "answer", rename_all = "snake_case")]
pub enum Answer {
    Found {
        #[serde(flatten)]
        found: Found,
    },
    Tables {
        #[serde(flatten)]
        tables: Tables,
    },
    Rows {
        rows: Rows,
    },
    Copied,
    Dropped {
        was_there: bool,
    },
    Refused {
        #[serde(flatten)]
        refusal: Refusal,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    pub databases: Vec<Database>,
    pub has_more: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tables {
    pub tables: Vec<TableName>,
    pub has_more: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableName {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schema: Option<String>,
    pub name: String,
}

pub struct Table {
    pub name: TableName,
    pub columns: Vec<Column>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Column {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    pub is_key: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub points_to: Option<PointsTo>,
}

pub fn is_a_name(text: &str) -> bool {
    text.chars().nth(MAX_NAME_CHARS).is_none()
}

fn cut(text: &str) -> String {
    text.chars().take(MAX_NAME_CHARS).collect()
}

impl Column {
    pub fn that_fits(self) -> Result<Self, Refusal> {
        if !is_a_name(&self.name) {
            return Err(Refusal::query("The name of a column is too long to show."));
        }
        let fits = |to: &PointsTo| {
            [&to.table, &to.column]
                .into_iter()
                .all(|one| is_a_name(one))
                && to.schema.as_deref().is_none_or(is_a_name)
        };
        Ok(Self {
            kind: self.kind.as_deref().map(cut),
            points_to: self.points_to.filter(fits),
            ..self
        })
    }

    pub fn named(name: &str) -> Self {
        Self {
            name: cut(name),
            kind: None,
            is_key: false,
            points_to: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PointsTo {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schema: Option<String>,
    pub table: String,
    pub column: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rows {
    pub columns: Vec<Column>,
    pub rows: Vec<Vec<Field>>,
    pub has_more: bool,
    pub can_go_on: bool,
    pub sql: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Field {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_cut: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "why", content = "message", rename_all = "snake_case")]
pub enum Refusal {
    Gone,
    AnotherNow,
    Elsewhere,
    NoTable,
    Query(String),
    TooSlow,
    Unreachable,
    SignIn,
    NotUnderstood,
    Interrupted,
    InUse,
    TooLarge,
    NoRoom,
    NotAllowed,
    NoProgram,
}

impl Refusal {
    pub fn query(message: &str) -> Self {
        Self::Query(message.chars().take(MAX_MESSAGE_CHARS).collect())
    }
}

pub fn written(
    asked: &Asked,
    kind: core::Kind,
    table: Option<&Table>,
    from: usize,
) -> Result<(core::Written, bool), Refusal> {
    let refused = || Refusal::NotUnderstood;
    match (asked, table) {
        (Asked::Sql { sql }, _) => {
            let written = core::typed(kind, sql).ok_or_else(refused)?;
            Ok((written, false))
        }
        (Asked::Table { .. }, Some(table)) if table.columns.is_empty() => {
            Err(Refusal::query("This table has no columns."))
        }
        (Asked::Table { filters, order, .. }, Some(table)) => {
            let filters: Option<Vec<_>> = filters.iter().map(filter).collect();
            let query = core::TableQuery {
                schema: table.name.schema.clone(),
                table: table.name.name.clone(),
                columns: table
                    .columns
                    .iter()
                    .map(|one| core::Named {
                        name: one.name.clone(),
                        kind: one.kind.clone(),
                    })
                    .collect(),
                key: table
                    .columns
                    .iter()
                    .filter(|one| one.is_key)
                    .map(|one| one.name.clone())
                    .collect(),
                filters: filters.ok_or_else(refused)?,
                order: order.as_ref().map(|order| core::Order {
                    column: order.column.clone(),
                    down: order.sort == Sort::Down,
                }),
            };
            let written = query.written(kind, from).ok_or_else(refused)?;
            Ok((written, query.goes_on()))
        }
        (Asked::Table { .. }, None) => Err(Refusal::NoTable),
    }
}

fn filter(
    Filter {
        column,
        test,
        value,
    }: &Filter,
) -> Option<core::Filter> {
    let compare = match (test, value.clone()) {
        (Test::Is, Some(value)) => core::Compare::Is(value),
        (Test::IsNot, Some(value)) => core::Compare::IsNot(value),
        (Test::Contains, Some(value)) => core::Compare::Contains(value),
        (Test::More, Some(value)) => core::Compare::More(value),
        (Test::Less, Some(value)) => core::Compare::Less(value),
        (Test::Null, None) => core::Compare::Null,
        (Test::NotNull, None) => core::Compare::NotNull,
        _ => return None,
    };
    Some(core::Filter {
        column: column.clone(),
        compare,
    })
}
