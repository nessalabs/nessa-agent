#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

use serde::{Deserialize, Serialize};
use std::time::Duration;

pub const PROGRAM_WORD: &str = "read-apis";
pub const QUESTION_VARIABLE: &str = "NESSA_APIS_QUESTION";
pub const MOST_FOR_THE_PROGRAM: Duration = Duration::from_secs(5);
pub const MAX_QUESTION_BYTES: usize = 64 * 1024;
pub const MAX_ANSWER_BYTES: usize = 48 * 1024;
pub const MAX_TEXT_BYTES: usize = 40 * 1024;
pub const MOST_REQUESTS: usize = 500;
pub const MAX_SHOWN_CHARS: usize = 200;
pub const MAX_METHOD_CHARS: usize = 32;
pub const MAX_FILE_CHARS: usize = 1_024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case", deny_unknown_fields)]
pub enum Question {
    List { folder: String },
    Get { folder: String, id: String },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Listed {
    pub id: String,
    pub file: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub method: String,
    pub address: String,
    pub mark: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    pub requests: Vec<Listed>,
    pub has_more: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Text {
    pub method: String,
    pub address: String,
    pub headers: String,
    pub body: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body_file: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Refusal {
    Gone,
    TooLarge,
    NotUnderstood,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "answer", rename_all = "snake_case")]
pub enum Answer {
    Found {
        #[serde(flatten)]
        found: Found,
    },
    Text {
        text: Text,
        mark: String,
    },
    Refused {
        refusal: Refusal,
    },
}
