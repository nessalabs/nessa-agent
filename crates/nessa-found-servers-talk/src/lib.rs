#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

use serde::{Deserialize, Serialize};
use std::net::IpAddr;
use std::time::Duration;

pub const PROGRAM_WORD: &str = "find-servers";
pub const QUESTION_VARIABLE: &str = "NESSA_FIND_SERVERS_QUESTION";
pub const MOST_FOR_THE_PROGRAM: Duration = Duration::from_secs(5);
pub const MAX_QUESTION_BYTES: usize = 64 * 1024;
pub const MAX_ANSWER_BYTES: usize = 512 * 1024;
pub const MOST_LISTENERS: usize = 256;
pub const MOST_PORTS: usize = 32;
pub const MAX_PROGRAM_CHARS: usize = 64;
pub const MAX_FOLDER_CHARS: usize = 200;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Question {
    pub folder: String,
    pub nessa: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Listening {
    pub process: u32,
    pub session: u32,
    pub program: String,
    pub folder: String,
    pub address: IpAddr,
    pub port: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "answer", rename_all = "snake_case")]
pub enum Answer {
    Found {
        listeners: Vec<Listening>,
        more: bool,
    },
    CouldNotLook,
}
