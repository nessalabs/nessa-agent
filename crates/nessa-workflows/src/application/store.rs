use async_trait::async_trait;
use serde_json::Value;
use tokio::sync::watch;

use crate::domain::{
    life::{End, Life, LifeRefusal},
    schedule::{Came, Off, Schedule},
    workflow::{Starts, StepId, Workflow},
    By, Owner, RunId, WorkflowId,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StoreProblem {
    NotFound,
    RevisionMoved { now: Option<u64> },
    RunsGoing,
    TooManyWorkflows,
    TooManyRuns,
    RunIdTaken,
    AnsweredAlready,
    Life(LifeRefusal),
    Unavailable(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keep {
    Kept,
    UntilDone,
    Leaving,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Scheduled {
    pub owner: Owner,
    pub workflow: WorkflowId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Saving {
    pub over: Option<u64>,
    pub next: Option<u64>,
    pub keep: Keep,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Taking {
    pub revision: u64,
    pub due: u64,
    pub now: u64,
    pub refused: Option<Off>,
    pub after: Option<u64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct KeptWorkflow {
    pub id: WorkflowId,
    pub revision: u64,
    pub workflow: Workflow,
    pub changed_at_ms: u64,
    pub maker: String,
    pub schedule: Schedule,
    pub keep: Keep,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkflowHead {
    pub id: WorkflowId,
    pub revision: u64,
    pub name: String,
    pub changed_at_ms: u64,
    pub starts: Option<Starts>,
    pub schedule: Schedule,
    pub keep: Keep,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NewRun {
    pub id: RunId,
    pub owner: Owner,
    pub workflow: WorkflowId,
    pub revision: u64,
    pub input: Value,
    pub by: By,
}

#[derive(Clone, Debug, PartialEq)]
pub struct KeptRun {
    pub id: RunId,
    pub owner: Owner,
    pub of: WorkflowId,
    pub revision: u64,
    pub workflow: Workflow,
    pub input: Value,
    pub life: Life,
    pub begun_by: String,
    pub begun_at_ms: u64,
    pub due_ms: Option<u64>,
    pub ended_at_ms: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunHead {
    pub id: RunId,
    pub life: Life,
    pub begun_by: String,
    pub begun_at_ms: u64,
    pub due_ms: Option<u64>,
    pub ended_at_ms: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answered {
    pub step: StepId,
    pub yes: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventKind {
    Saved,
    Deleted,
    Started,
    Answered,
    StopAsked,
    TriedAgain,
    Ended,
    PassedOver,
    SwitchedOff,
    Retired,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    pub at_ms: u64,
    pub kind: EventKind,
    pub by: Option<By>,
    pub workflow: String,
    pub run: Option<String>,
    pub detail: Value,
}

#[async_trait]
pub trait WorkflowStore: Send + Sync {
    fn changes(&self) -> watch::Receiver<u64>;

    async fn save(
        &self,
        owner: &Owner,
        id: &WorkflowId,
        workflow: &Workflow,
        saving: Saving,
        by: &By,
    ) -> Result<u64, StoreProblem>;
    async fn workflow(
        &self,
        owner: &Owner,
        id: &WorkflowId,
    ) -> Result<Option<KeptWorkflow>, StoreProblem>;
    async fn workflows(&self, owner: &Owner) -> Result<Vec<WorkflowHead>, StoreProblem>;
    async fn delete(&self, owner: &Owner, id: &WorkflowId, by: &By) -> Result<(), StoreProblem>;

    async fn retire(
        &self,
        owner: &Owner,
        id: &WorkflowId,
        over: u64,
        by: &By,
    ) -> Result<(), StoreProblem>;
    async fn armed(&self) -> Result<Vec<(Scheduled, u64)>, StoreProblem>;
    async fn take_due(
        &self,
        what: &Scheduled,
        taking: Taking,
    ) -> Result<(Came, Option<RunId>), StoreProblem>;

    async fn begin(&self, run: NewRun) -> Result<KeptRun, StoreProblem>;
    async fn run(&self, id: &RunId) -> Result<Option<KeptRun>, StoreProblem>;
    async fn runs(
        &self,
        owner: &Owner,
        of: &WorkflowId,
        most: usize,
    ) -> Result<Vec<RunHead>, StoreProblem>;
    async fn looked_after(&self) -> Result<Vec<RunId>, StoreProblem>;
    async fn answer(&self, run: &RunId, given: &Answered, by: &By) -> Result<(), StoreProblem>;
    async fn answers(&self, run: &RunId) -> Result<Vec<Answered>, StoreProblem>;
    async fn ask_stop(&self, run: &RunId, by: &By) -> Result<Life, StoreProblem>;
    async fn try_again(&self, run: &RunId, by: &By) -> Result<Life, StoreProblem>;
    async fn end(&self, run: &RunId, end: End, left: &[StepId]) -> Result<Life, StoreProblem>;
    async fn events(&self, owner: &Owner, of: &WorkflowId) -> Result<Vec<Event>, StoreProblem>;
}
