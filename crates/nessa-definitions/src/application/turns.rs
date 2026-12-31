use async_trait::async_trait;

use super::ports::{Page, StoreProblem};
use super::service::Definitions;
use crate::domain::{DefinitionId, Exact, Owner};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Finished,
    Stopped,
    Failed,
}

impl Outcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Finished => "finished",
            Self::Stopped => "stopped",
            Self::Failed => "failed",
        }
    }

    pub fn read(outcome: &str) -> Option<Self> {
        match outcome {
            "finished" => Some(Self::Finished),
            "stopped" => Some(Self::Stopped),
            "failed" => Some(Self::Failed),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Turn {
    pub chat: String,
    pub turn: String,
    pub ended_at_ms: u64,
    pub duration_ms: u64,
    pub outcome: Outcome,
    pub error: Option<String>,
    pub model: Option<String>,
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    pub tool_calls: u64,
    pub tool_failures: u64,
    pub tool_denials: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Used {
    pub agent: Option<Exact>,
    pub skills: Vec<Exact>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptTurn {
    pub number: u64,
    pub version: u32,
    pub loads: u64,
    pub turn: Turn,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Numbers {
    pub version: u32,
    pub turns: u64,
    pub finished: u64,
    pub stopped: u64,
    pub failed: u64,
    pub turns_loaded: u64,
    pub duration_ms: u64,
    pub turns_with_tokens: u64,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub tool_calls: u64,
    pub tool_failures: u64,
    pub tool_denials: u64,
    pub last_at_ms: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TurnsAsked {
    pub version: Option<u32>,
    pub before: Option<u64>,
    pub most: usize,
}

#[async_trait]
pub trait TurnStore: Send + Sync {
    async fn ended(&self, owner: &Owner, used: Used, turn: Turn) -> Result<(), StoreProblem>;

    async fn loaded(&self, chat: &str, turn: &str, skill: &Exact) -> Result<(), StoreProblem>;

    async fn numbers(
        &self,
        owner: &Owner,
        id: &DefinitionId,
        before: Option<u32>,
        most: usize,
    ) -> Result<Page<Numbers>, StoreProblem>;

    async fn turns(
        &self,
        owner: &Owner,
        id: &DefinitionId,
        asked: TurnsAsked,
    ) -> Result<Page<KeptTurn>, StoreProblem>;
}

impl Definitions {
    pub async fn ended(&self, owner: &Owner, used: Used, turn: Turn) -> Result<(), StoreProblem> {
        self.turn_store().ended(owner, used, turn).await
    }

    pub async fn loaded(&self, chat: &str, turn: &str, skill: &Exact) -> Result<(), StoreProblem> {
        self.turn_store().loaded(chat, turn, skill).await
    }

    pub async fn numbers(
        &self,
        owner: &Owner,
        id: &DefinitionId,
        before: Option<u32>,
        most: usize,
    ) -> Result<Option<Page<Numbers>>, StoreProblem> {
        if self.store().one(owner, id).await?.is_none() {
            return Ok(None);
        }
        let numbers = self.turn_store().numbers(owner, id, before, most);
        numbers.await.map(Some)
    }

    pub async fn turns(
        &self,
        owner: &Owner,
        id: &DefinitionId,
        asked: TurnsAsked,
    ) -> Result<Option<Page<KeptTurn>>, StoreProblem> {
        if self.store().one(owner, id).await?.is_none() {
            return Ok(None);
        }
        self.turn_store().turns(owner, id, asked).await.map(Some)
    }
}
