use serde::{Deserialize, Serialize};

use super::time::Time;
use super::told::{Behind, Chat, Message, Part, Person};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub enum Missing {
    Mac,
    FullDiskAccess,
    Messages,
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub enum Refused {
    NotReady(Missing),
    NobodyFound,
    NoSuchMessage,
    Failed(String),
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Deserialize, Serialize)]
pub struct Which {
    pub with: Option<String>,
    pub text: Option<String>,
    pub since: Option<Time>,
    pub until: Option<Time>,
    pub unread: bool,
    pub before: Option<String>,
    pub most: usize,
}

pub trait Library: Send + Sync + 'static {
    fn missing(&self) -> Result<Option<Missing>, Refused>;
    fn people(&self, words: &str, most: usize) -> Result<(Vec<Person>, bool), Refused>;
    fn behind(&self, address: &str) -> Result<Behind, Refused>;
    fn chats(
        &self,
        words: Option<&str>,
        unread: bool,
        most: usize,
    ) -> Result<(Vec<Chat>, bool), Refused>;
    fn messages(&self, which: &Which) -> Result<Part<Message>, Refused>;
}
