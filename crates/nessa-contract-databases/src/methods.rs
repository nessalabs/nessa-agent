#![allow(clippy::enum_variant_names)]
use std::time::Duration;

use nessa_product_values::{ErrorCode, Method, ProductLane, TimeLimit};
use serde_json::{json, Value};

use crate::shapes;

pub mod names {
    pub const DATABASES_LIST: &str = "databases.list";
    pub const DATABASES_LIST_TABLES: &str = "databases.listTables";
    pub const DATABASES_LIST_ROWS: &str = "databases.listRows";
    pub const ALL: &[&str] = &[DATABASES_LIST, DATABASES_LIST_TABLES, DATABASES_LIST_ROWS];
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DatabasesListError {
    SessionNotFound,
    SessionWorksElsewhere,
    DatabaseNotAnswered,
    DatabasesBusy,
}
impl ErrorCode for DatabasesListError {
    fn code(&self) -> &'static str {
        match *self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionWorksElsewhere => "session_works_elsewhere",
            Self::DatabaseNotAnswered => "database_not_answered",
            Self::DatabasesBusy => "databases_busy",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DatabasesListTablesError {
    SessionNotFound,
    SessionWorksElsewhere,
    DatabaseGone,
    DatabaseIsAnother,
    DatabaseElsewhere,
    DatabaseQueryRefused(shapes::DatabaseQueryRefusedDetails),
    DatabaseTooSlow,
    DatabaseUnreachable,
    DatabaseSignInRefused,
    DatabaseNotAnswered,
    DatabaseQuestionReplaced,
    DatabasesBusy,
}
impl ErrorCode for DatabasesListTablesError {
    fn code(&self) -> &'static str {
        match self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionWorksElsewhere => "session_works_elsewhere",
            Self::DatabaseGone => "database_gone",
            Self::DatabaseIsAnother => "database_is_another",
            Self::DatabaseElsewhere => "database_elsewhere",
            Self::DatabaseQueryRefused(_) => "database_query_refused",
            Self::DatabaseTooSlow => "database_too_slow",
            Self::DatabaseUnreachable => "database_unreachable",
            Self::DatabaseSignInRefused => "database_sign_in_refused",
            Self::DatabaseNotAnswered => "database_not_answered",
            Self::DatabaseQuestionReplaced => "database_question_replaced",
            Self::DatabasesBusy => "databases_busy",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::DatabaseQueryRefused(details) => Some(json!(details)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DatabasesListRowsError {
    SessionNotFound,
    SessionWorksElsewhere,
    DatabaseGone,
    DatabaseIsAnother,
    DatabaseElsewhere,
    DatabaseTableNotFound,
    DatabaseQueryRefused(shapes::DatabaseQueryRefusedDetails),
    DatabaseTooSlow,
    DatabaseUnreachable,
    DatabaseSignInRefused,
    DatabaseNotAnswered,
    DatabaseQuestionReplaced,
    DatabasesBusy,
}
impl ErrorCode for DatabasesListRowsError {
    fn code(&self) -> &'static str {
        match self {
            Self::SessionNotFound => "session_not_found",
            Self::SessionWorksElsewhere => "session_works_elsewhere",
            Self::DatabaseGone => "database_gone",
            Self::DatabaseIsAnother => "database_is_another",
            Self::DatabaseElsewhere => "database_elsewhere",
            Self::DatabaseTableNotFound => "database_table_not_found",
            Self::DatabaseQueryRefused(_) => "database_query_refused",
            Self::DatabaseTooSlow => "database_too_slow",
            Self::DatabaseUnreachable => "database_unreachable",
            Self::DatabaseSignInRefused => "database_sign_in_refused",
            Self::DatabaseNotAnswered => "database_not_answered",
            Self::DatabaseQuestionReplaced => "database_question_replaced",
            Self::DatabasesBusy => "databases_busy",
        }
    }
    fn details(&self) -> Option<Value> {
        match self {
            Self::DatabaseQueryRefused(details) => Some(json!(details)),
            _ => None,
        }
    }
}
pub struct DatabasesList;
impl Method for DatabasesList {
    const NAME: &'static str = names::DATABASES_LIST;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("terminals.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(40000));
    type Params = shapes::DatabasesListParams;
    type Answer = shapes::DatabasesListResult;
    type Error = DatabasesListError;
}
pub struct DatabasesListTables;
impl Method for DatabasesListTables {
    const NAME: &'static str = names::DATABASES_LIST_TABLES;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("terminals.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(40000));
    type Params = shapes::DatabasesListTablesParams;
    type Answer = shapes::DatabasesListTablesResult;
    type Error = DatabasesListTablesError;
}
pub struct DatabasesListRows;
impl Method for DatabasesListRows {
    const NAME: &'static str = names::DATABASES_LIST_ROWS;
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = Some("terminals.manage");
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_millis(40000));
    type Params = shapes::DatabasesListRowsParams;
    type Answer = shapes::DatabasesListRowsResult;
    type Error = DatabasesListRowsError;
}
