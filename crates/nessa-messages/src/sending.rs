use async_trait::async_trait;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub enum NotSent {
    NotOnThisComputer,
    WaitsForTheirYes,
    NotAllowed,
    Failed(String),
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub enum Outcome {
    Sent,
    NotSent(NotSent),
    Unknown,
}

pub trait Sender: Send + Sync + 'static {
    fn send(&self, to: &str, text: &str) -> Outcome;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Order {
    pub id: String,
    pub chat: String,
    pub who: String,
    pub to: String,
    pub text: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Standing {
    Go,
    Sent { words: String },
    Unknown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Stood {
    NotOut,
    Going,
    Out { these_words: bool },
    Unknown,
}

#[derive(Debug, Eq, PartialEq)]
pub struct NotKept(pub String);

#[async_trait]
pub trait Orders: Send + Sync + 'static {
    async fn begin(&self, order: &Order, now: u64) -> Result<Standing, NotKept>;
    async fn stood(&self, id: &str, text: &str) -> Result<Stood, NotKept>;
    async fn ended(&self, order: &Order, outcome: &Outcome, now: u64) -> Result<(), NotKept>;
    async fn forget(&self, chat: &str) -> Result<(), NotKept>;
}
