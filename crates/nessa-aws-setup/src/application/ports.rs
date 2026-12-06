use crate::domain::{ChangeSetId, ExecuteAnswer, Offer, Run, Seen, Settled};
use async_trait::async_trait;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Form {
    pub gateway_address: String,
    pub hosted_zone_id: Option<String>,
    pub admin_email: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Release {
    pub version: String,
    pub bundle_url: String,
    pub bundle_sha256: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChangeAction {
    Add,
    Modify,
    Remove,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Change {
    pub action: ChangeAction,
    pub logical_id: String,
    pub kind: String,
    pub replaces: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Plan {
    pub set: ChangeSetId,
    pub changes: Vec<Change>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StackError {
    Denied(String),
    Unavailable(String),
}

impl StackError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Denied(_) => "aws_denied",
            Self::Unavailable(_) => "aws_unavailable",
        }
    }
}

#[async_trait]
pub trait Stacks: Send + Sync {
    async fn look(&self, release: &Release) -> Result<Seen, StackError>;
    async fn plan(
        &self,
        run: Run,
        offer: Offer,
        form: Option<&Form>,
        release: &Release,
    ) -> Result<Option<Plan>, StackError>;
    async fn discard(&self, set: &ChangeSetId, offer: Offer) -> Result<(), StackError>;
    async fn execute(&self, set: &ChangeSetId) -> Result<ExecuteAnswer, StackError>;
    async fn settled(&self) -> Result<Option<Settled>, StackError>;
    async fn protect(&self) -> Result<(), StackError>;
    async fn remove(&self) -> Result<(), StackError>;
}

#[async_trait]
pub trait Releases: Send + Sync {
    async fn serves(&self, release: &Release) -> Result<bool, StackError>;
}
