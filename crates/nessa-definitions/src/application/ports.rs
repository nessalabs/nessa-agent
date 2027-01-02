use std::collections::BTreeMap;

use async_trait::async_trait;

use crate::domain::{
    DefinitionId, Files, Invalid, Kind, Look, Name, Origin, Owner, Place, Refusal, Runs, Source,
    Versions,
};

use super::service::By;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoreProblem(pub String);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    pub versions: Versions,
    pub look: Option<Look>,
    pub latest_digest: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub id: DefinitionId,
    pub description: String,
    pub versions: Versions,
    pub changed_at_ms: u64,
    pub look: Option<Look>,
    pub turns: u64,
    pub runs: Option<Runs>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Made {
    pub version: u32,
    pub digest: String,
    pub note: String,
    pub by: String,
    pub at_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Saved {
    pub made: Made,
    pub files: Files,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page<Row> {
    pub rows: Vec<Row>,
    pub more: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewVersion {
    pub description: String,
    pub digest: String,
    pub note: String,
    pub files: Files,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
    Save,
    Use,
    Archive,
    Restore,
    Look,
    AddFound(Place),
}

impl Asked {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Save => "save",
            Self::Use => "use",
            Self::Archive => "archive",
            Self::Restore => "restore",
            Self::Look => "look",
            Self::AddFound(_) => "add_found",
        }
    }

    pub fn came_from(&self) -> Option<String> {
        match self {
            Self::AddFound(place) => Some(place.written()),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Done {
    pub versions: Versions,
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub after: Versions,
    pub look: Option<Look>,
    pub version: u32,
    pub add: Option<Box<NewVersion>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChangeProblem {
    NotFound,
    SkillNotFound,
    Invalid(Invalid),
    Refused(Refusal),
    TooManyDefinitions,
    RequestReused,
    Unavailable(String),
}

impl From<StoreProblem> for ChangeProblem {
    fn from(StoreProblem(why): StoreProblem) -> Self {
        Self::Unavailable(why)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Admission {
    Owner,
    Grant,
    Share,
    Visitor,
    App,
}

impl Admission {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Owner => "owner",
            Self::Grant => "grant",
            Self::Share => "share",
            Self::Visitor => "visitor",
            Self::App => "app",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decision {
    pub allowed: bool,
    pub policies: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicyUnavailable;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asker {
    pub who: String,
    pub admission: Admission,
    pub through: String,
    pub call: &'static str,
}

pub trait DefinitionPolicyEvaluator: Send + Sync {
    fn may_use(
        &self,
        owner: &Owner,
        who: &str,
        admission: Admission,
    ) -> Result<Decision, PolicyUnavailable>;
}

pub type Decides = Box<dyn FnOnce(Option<&Kept>, usize) -> Result<Change, ChangeProblem> + Send>;

#[async_trait]
pub trait DefinitionStore: Send + Sync {
    async fn decided(
        &self,
        owner: &Owner,
        asker: &Asker,
        decision: &Decision,
    ) -> Result<(), StoreProblem>;

    async fn list(
        &self,
        owner: &Owner,
        kind: Kind,
        after: Option<&Name>,
        most: usize,
    ) -> Result<Page<Listed>, StoreProblem>;

    async fn one(&self, owner: &Owner, id: &DefinitionId)
        -> Result<Option<Versions>, StoreProblem>;

    async fn listed(
        &self,
        owner: &Owner,
        id: &DefinitionId,
    ) -> Result<Option<Listed>, StoreProblem>;

    async fn version(
        &self,
        owner: &Owner,
        id: &DefinitionId,
        version: u32,
    ) -> Result<Option<Saved>, StoreProblem>;

    async fn versions(
        &self,
        owner: &Owner,
        id: &DefinitionId,
        before: Option<u32>,
        most: usize,
    ) -> Result<Page<Made>, StoreProblem>;

    async fn has_files(
        &self,
        owner: &Owner,
        id: &DefinitionId,
        digest: &str,
    ) -> Result<bool, StoreProblem>;

    async fn change(
        &self,
        owner: &Owner,
        id: &DefinitionId,
        by: &By,
        asked: Asked,
        digest: String,
        decides: Decides,
    ) -> Result<Done, ChangeProblem>;
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Places {
    pub found: Vec<Place>,
    pub origins: BTreeMap<Place, Origin>,
    pub unread: Vec<Source>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lying {
    pub files: Vec<(String, String)>,
    pub left_out: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotRead {
    Gone,
    Unreadable,
    TooMuch,
}

#[async_trait]
pub trait Elsewhere: Send + Sync {
    async fn places(&self) -> Places;

    async fn read(&self, place: &Place) -> Result<Lying, NotRead>;
}
