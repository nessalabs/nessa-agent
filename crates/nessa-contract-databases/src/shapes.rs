#![allow(clippy::enum_variant_names)]
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum DatabaseErrorCode {
    #[serde(rename = "session_not_found")]
    SessionNotFound,
    #[serde(rename = "session_works_elsewhere")]
    SessionWorksElsewhere,
    #[serde(rename = "database_gone")]
    DatabaseGone,
    #[serde(rename = "database_is_another")]
    DatabaseIsAnother,
    #[serde(rename = "database_elsewhere")]
    DatabaseElsewhere,
    #[serde(rename = "database_table_not_found")]
    DatabaseTableNotFound,
    #[serde(rename = "database_query_refused")]
    DatabaseQueryRefused,
    #[serde(rename = "database_too_slow")]
    DatabaseTooSlow,
    #[serde(rename = "database_unreachable")]
    DatabaseUnreachable,
    #[serde(rename = "database_sign_in_refused")]
    DatabaseSignInRefused,
    #[serde(rename = "database_not_answered")]
    DatabaseNotAnswered,
    #[serde(rename = "database_question_replaced")]
    DatabaseQuestionReplaced,
    #[serde(rename = "databases_busy")]
    DatabasesBusy,
    #[serde(rename = "session_is_working")]
    SessionIsWorking,
    #[serde(rename = "database_copy_not_found")]
    DatabaseCopyNotFound,
    #[serde(rename = "database_there_now")]
    DatabaseThereNow,
    #[serde(rename = "database_not_ignored")]
    DatabaseNotIgnored,
    #[serde(rename = "database_in_use")]
    DatabaseInUse,
    #[serde(rename = "database_too_large")]
    DatabaseTooLarge,
    #[serde(rename = "database_no_room")]
    DatabaseNoRoom,
}
impl DatabaseErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionWorksElsewhere => "session_works_elsewhere",
            Self::DatabaseGone => "database_gone",
            Self::DatabaseIsAnother => "database_is_another",
            Self::DatabaseElsewhere => "database_elsewhere",
            Self::DatabaseTableNotFound => "database_table_not_found",
            Self::DatabaseQueryRefused => "database_query_refused",
            Self::DatabaseTooSlow => "database_too_slow",
            Self::DatabaseUnreachable => "database_unreachable",
            Self::DatabaseSignInRefused => "database_sign_in_refused",
            Self::DatabaseNotAnswered => "database_not_answered",
            Self::DatabaseQuestionReplaced => "database_question_replaced",
            Self::DatabasesBusy => "databases_busy",
            Self::SessionIsWorking => "session_is_working",
            Self::DatabaseCopyNotFound => "database_copy_not_found",
            Self::DatabaseThereNow => "database_there_now",
            Self::DatabaseNotIgnored => "database_not_ignored",
            Self::DatabaseInUse => "database_in_use",
            Self::DatabaseTooLarge => "database_too_large",
            Self::DatabaseNoRoom => "database_no_room",
        }
    }
}
impl nessa_product_values::ErrorCode for DatabaseErrorCode {
    fn code(&self) -> &'static str {
        self.as_str()
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DatabaseQueryRefusedDetails {
    pub message: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum DatabaseEngine {
    #[serde(rename = "postgres")]
    Postgres,
    #[serde(rename = "sqlite")]
    Sqlite,
}
impl DatabaseEngine {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Postgres => "postgres",
            Self::Sqlite => "sqlite",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Database {
    pub source: String,
    pub engine: DatabaseEngine,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port: Option<u64>,
    pub is_here: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DatabaseTable {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schema: Option<String>,
    pub name: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DatabaseColumnTarget {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schema: Option<String>,
    pub table: String,
    pub column: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DatabaseColumn {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    pub is_key: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub points_to: Option<DatabaseColumnTarget>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DatabaseCell {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_cut: Option<bool>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum DatabaseTest {
    #[serde(rename = "is")]
    Is,
    #[serde(rename = "is_not")]
    IsNot,
    #[serde(rename = "contains")]
    Contains,
    #[serde(rename = "more")]
    More,
    #[serde(rename = "less")]
    Less,
    #[serde(rename = "null")]
    Null,
    #[serde(rename = "not_null")]
    NotNull,
}
impl DatabaseTest {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Is => "is",
            Self::IsNot => "is_not",
            Self::Contains => "contains",
            Self::More => "more",
            Self::Less => "less",
            Self::Null => "null",
            Self::NotNull => "not_null",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DatabaseFilter {
    pub column: String,
    pub test: DatabaseTest,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DatabaseOrder {
    pub column: String,
    pub is_down: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum DatabaseCopyMissing {
    #[serde(rename = "in_use")]
    InUse,
    #[serde(rename = "too_large")]
    TooLarge,
    #[serde(rename = "too_slow")]
    TooSlow,
    #[serde(rename = "no_room")]
    NoRoom,
    #[serde(rename = "not_ignored")]
    NotIgnored,
    #[serde(rename = "not_looked_for")]
    NotLookedFor,
    #[serde(rename = "address")]
    Address,
    #[serde(rename = "failed")]
    Failed,
    #[serde(rename = "server_off")]
    ServerOff,
    #[serde(rename = "not_allowed")]
    NotAllowed,
    #[serde(rename = "no_program")]
    NoProgram,
    #[serde(rename = "shared")]
    Shared,
}
impl DatabaseCopyMissing {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InUse => "in_use",
            Self::TooLarge => "too_large",
            Self::TooSlow => "too_slow",
            Self::NoRoom => "no_room",
            Self::NotIgnored => "not_ignored",
            Self::NotLookedFor => "not_looked_for",
            Self::Address => "address",
            Self::Failed => "failed",
            Self::ServerOff => "server_off",
            Self::NotAllowed => "not_allowed",
            Self::NoProgram => "no_program",
            Self::Shared => "shared",
        }
    }
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DatabaseCopy {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub missing: Option<DatabaseCopyMissing>,
    pub can_set_back: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DatabaseCopies {
    pub items: Vec<DatabaseCopy>,
    pub has_more: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DatabasesListParams {
    pub session_id: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DatabasesListResult {
    pub items: Vec<Database>,
    pub has_more: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copies: Option<DatabaseCopies>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DatabasesListTablesParams {
    pub session_id: String,
    pub view_id: String,
    pub number: u64,
    pub database: Database,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DatabasesListTablesResult {
    pub items: Vec<DatabaseTable>,
    pub has_more: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DatabasesListRowsParams {
    pub session_id: String,
    pub view_id: String,
    pub number: u64,
    pub database: Database,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub table: Option<DatabaseTable>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filters: Option<Vec<DatabaseFilter>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<DatabaseOrder>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sql: Option<String>,
    pub from: u64,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DatabasesListRowsResult {
    pub columns: Vec<DatabaseColumn>,
    pub items: Vec<Vec<DatabaseCell>>,
    pub has_more: bool,
    pub can_go_on: bool,
    pub sql: String,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DatabasesSetBackParams {
    pub request_id: String,
    pub session_id: String,
    pub path: String,
    pub replaces: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DatabasesSetBackResult {}
