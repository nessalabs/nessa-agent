use crate::domain::{
    ChangeSetId, CompanySignIn, ExecuteAnswer, Offer, Progress, Run, Seen, Settled,
};
use async_trait::async_trait;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Sizes {
    pub gateway: String,
    pub database: String,
    pub two_zones: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Form {
    pub gateway_address: String,
    pub admin_email: String,
    pub sizes: Sizes,
    pub sign_in: Option<SignInTyped>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SignInTyped {
    pub issuer: String,
    pub client_id: String,
    pub enterprise_name: Option<String>,
}

pub trait StackFile: Send + Sync {
    fn text(&self, sizes: Option<&Sizes>) -> Result<String, StackError>;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Release {
    pub version: String,
    pub bundle_url: String,
    pub bundle_sha256: String,
    pub sandbox: Option<SandboxArchive>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SandboxArchive {
    pub url: String,
    pub sha256: String,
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
pub enum StackError {
    SignedOut(String),
    Denied(String),
    Unavailable(String),
    Stuck(String),
}

impl StackError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::SignedOut(_) => "aws_signed_out",
            Self::Denied(_) => "aws_denied",
            Self::Unavailable(_) => "aws_unavailable",
            Self::Stuck(_) => "aws_stack_stuck",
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
    ) -> Result<Option<ChangeSetId>, StackError>;
    async fn shown(&self, set: &ChangeSetId) -> Result<Vec<Change>, StackError>;
    async fn discard(&self, set: &ChangeSetId) -> Result<(), StackError>;
    async fn execute(&self, set: &ChangeSetId) -> Result<ExecuteAnswer, StackError>;
    async fn settled(&self) -> Result<Option<Settled>, StackError>;
    async fn asked(&self) -> Result<Vec<Change>, StackError>;
    async fn progress(&self) -> Result<Progress, StackError>;
    async fn protect(&self) -> Result<(), StackError>;
    async fn remove(&self) -> Result<(), StackError>;
}

#[async_trait]
pub trait Releases: Send + Sync {
    async fn serves(&self, release: &Release) -> Result<bool, StackError>;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Served {
    pub origin: String,
    pub address: Option<String>,
    pub recorded: bool,
    pub issuer: Option<String>,
}

#[async_trait]
pub trait GatewayOrigin: Send + Sync {
    async fn served(&self) -> Result<Option<Served>, StackError>;
}

#[async_trait]
pub trait Zones: Send + Sync {
    async fn holding(&self, address: &str) -> Result<Option<String>, StackError>;
}

#[async_trait]
pub trait CompanySignIns: Send + Sync {
    async fn checked(&self, typed: &SignInTyped) -> Result<CompanySignIn, StackError>;
}

#[async_trait]
pub trait HostImages: Send + Sync {
    async fn current(&self) -> Result<String, StackError>;
}

#[async_trait]
impl<T: Releases + ?Sized> Releases for std::sync::Arc<T> {
    async fn serves(&self, release: &Release) -> Result<bool, StackError> {
        (**self).serves(release).await
    }
}

#[async_trait]
impl<T: Stacks + ?Sized> Stacks for std::sync::Arc<T> {
    async fn look(&self, release: &Release) -> Result<Seen, StackError> {
        (**self).look(release).await
    }

    async fn plan(
        &self,
        run: Run,
        offer: Offer,
        form: Option<&Form>,
        release: &Release,
    ) -> Result<Option<ChangeSetId>, StackError> {
        (**self).plan(run, offer, form, release).await
    }

    async fn shown(&self, set: &ChangeSetId) -> Result<Vec<Change>, StackError> {
        (**self).shown(set).await
    }

    async fn discard(&self, set: &ChangeSetId) -> Result<(), StackError> {
        (**self).discard(set).await
    }

    async fn execute(&self, set: &ChangeSetId) -> Result<ExecuteAnswer, StackError> {
        (**self).execute(set).await
    }

    async fn settled(&self) -> Result<Option<Settled>, StackError> {
        (**self).settled().await
    }

    async fn asked(&self) -> Result<Vec<Change>, StackError> {
        (**self).asked().await
    }

    async fn progress(&self) -> Result<Progress, StackError> {
        (**self).progress().await
    }

    async fn protect(&self) -> Result<(), StackError> {
        (**self).protect().await
    }

    async fn remove(&self) -> Result<(), StackError> {
        (**self).remove().await
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Write {
    Plan(Offer),
    Discard(ChangeSetId),
    Execute(ChangeSetId),
    Protect,
    Remove,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Answer {
    Done,
    Planned(Option<ChangeSetId>),
    Executed(ExecuteAnswer),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Stage {
    Asked,
    Answered(Result<Answer, StackError>),
    Settled(Settled),
    Unfollowed,
    Left,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Subject {
    pub setup: u64,
    pub profile: String,
    pub region: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Evidence {
    pub subject: Subject,
    pub run: u64,
    pub by: String,
    pub write: Write,
    pub stage: Stage,
}

pub trait SetupAudit: Send + Sync {
    fn record(&self, evidence: &Evidence) -> Result<(), String>;
}
