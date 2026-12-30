use nessa_databases_core as core;
use serde::{Deserialize, Serialize};

pub const MAX_ANSWER_BYTES: usize = 1024 * 1024;
pub const MAX_MESSAGE_CHARS: usize = 500;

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
        databases: Vec<Database>,
    },
    Tables {
        tables: Vec<Table>,
    },
    Rows {
        rows: Rows,
    },
    Refused {
        #[serde(flatten)]
        refusal: Refusal,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Table {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schema: Option<String>,
    pub name: String,
    pub columns: Vec<Column>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Column {
    pub name: String,
    pub kind: String,
    pub is_key: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub points_to: Option<PointsTo>,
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
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Field>>,
    pub has_more: bool,
    pub can_go_on: bool,
    pub sql: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Field {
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
}

impl Refusal {
    pub(crate) fn query(message: &str) -> Self {
        Self::Query(message.chars().take(MAX_MESSAGE_CHARS).collect())
    }
}

pub(crate) fn written(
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
        (Asked::Table { filters, order, .. }, Some(table)) => {
            let filters: Option<Vec<_>> = filters.iter().map(filter).collect();
            let query = core::TableQuery {
                schema: table.schema.clone(),
                table: table.name.clone(),
                columns: table.columns.iter().map(|one| one.name.clone()).collect(),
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
