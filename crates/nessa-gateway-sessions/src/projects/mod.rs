mod answers;
mod fit;
mod handlers;
mod icon;
mod making;
mod request;

use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth::application::ports::AccessAdmission;
use nessa_auth::domain::Owner;
use nessa_contract_sessions::shapes::ChannelIcon;
use nessa_conversation::application::{
    ChannelError, ChannelListing, ConversationCaller, FolderPack, PlacedChannel, SeedChunk,
    SeedState,
};
use nessa_conversation::domain::{Channel, ChannelId, ChannelPlace, ChannelRequest, ChannelTwin};
use nessa_conversation::refused_channel;
use nessa_gateway_frame::Routes;
use nessa_issues::application::{SourceKind, SourceRefused, SourceView};
use nessa_issues::domain::GithubRepo;
use nessa_product_values::shapes::ChannelErrorCode;
use nessa_product_values::Applied;

use nessa_session_view::domain::ConversationModelId;
use nessa_types::agents::AgentId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotDone {
    pub code: ChannelErrorCode,
    pub applied: Applied,
}

impl NotDone {
    pub(crate) fn before_the_work(self) -> Self {
        Self {
            applied: Applied::No,
            ..self
        }
    }

    pub(crate) fn after_the_work(self) -> Self {
        Self {
            applied: Applied::Unknown,
            ..self
        }
    }
}

impl From<ChannelError> for NotDone {
    fn from(error: ChannelError) -> Self {
        Self {
            code: refused_channel::code(error),
            applied: refused_channel::applied(error),
        }
    }
}

pub type FitIcon = fn(Vec<u8>) -> Option<ChannelIcon>;

#[async_trait]
pub trait KeptProjects: Send + Sync {
    fn whose(&self, by: &ConversationCaller) -> Result<Owner, NotDone>;

    async fn list(&self, by: &ConversationCaller) -> Result<ChannelListing, NotDone>;

    async fn icon(
        &self,
        by: &ConversationCaller,
        project: &ChannelId,
        fit: FitIcon,
    ) -> Result<Option<ChannelIcon>, NotDone>;

    async fn set_coordinator(
        &self,
        by: &ConversationCaller,
        project: &ChannelId,
        on: bool,
    ) -> Result<PlacedChannel, NotDone>;

    async fn set_defaults(
        &self,
        by: &ConversationCaller,
        project: &ChannelId,
        agent: AgentId,
        model: ConversationModelId,
    ) -> Result<PlacedChannel, NotDone>;

    async fn set_home(
        &self,
        by: &ConversationCaller,
        project: &ChannelId,
        expected_version: u64,
        home: Option<ChannelTwin>,
    ) -> Result<PlacedChannel, NotDone>;
}

#[async_trait]
pub trait MadeProjects: Send + Sync {
    fn id(&self, by: &ConversationCaller, owner: &Owner, request_id: &str) -> ChannelId;

    fn offers(&self, agent: AgentId) -> bool;

    async fn made_before(
        &self,
        by: &ConversationCaller,
        owner: &Owner,
        request_id: &str,
    ) -> Result<bool, NotDone>;

    async fn make(
        &self,
        by: ConversationCaller,
        owner: Owner,
        request_id: String,
        asked: ChannelRequest,
    ) -> Result<Channel, NotDone>;

    async fn place_of(&self, project: &Channel) -> Result<ChannelPlace, NotDone>;
}

#[async_trait]
pub trait FolderCopies: Send + Sync {
    async fn pack(
        &self,
        by: &ConversationCaller,
        project: &ChannelId,
    ) -> Result<FolderPack, NotDone>;

    async fn read(
        &self,
        by: &ConversationCaller,
        project: &ChannelId,
        digest: String,
        offset: u64,
    ) -> Result<Vec<u8>, NotDone>;

    async fn seed(
        &self,
        by: &ConversationCaller,
        project: &ChannelId,
        part: SeedChunk,
    ) -> Result<SeedState, NotDone>;
}

pub type Turn = Box<dyn Send>;

#[async_trait]
pub trait IssueOrigins: Send + Sync {
    async fn turn(&self, owner: &Owner, project: &ChannelId) -> Option<Turn>;

    async fn set_aside(
        &self,
        owner: &Owner,
        project: &ChannelId,
        repository: &GithubRepo,
    ) -> Result<SourceKind, SourceRefused>;

    async fn let_go(&self, owner: &Owner, project: &ChannelId) -> Result<(), SourceRefused>;

    async fn arm(&self, owner: &Owner, project: &ChannelId, kind: SourceKind)
        -> Option<SourceView>;

    async fn view(&self, owner: &Owner, project: &ChannelId) -> Option<SourceView>;
}

pub struct ProjectsArea {
    pub kept: Arc<dyn KeptProjects>,
    pub made: Arc<dyn MadeProjects>,
    pub copies: Arc<dyn FolderCopies>,
    pub issues: Option<Arc<dyn IssueOrigins>>,
    pub teams: Option<Arc<dyn AccessAdmission>>,
}

impl ProjectsArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<nessa_contract_sessions::methods::ChannelCreate, _>(&area)
            .on::<nessa_contract_sessions::methods::ChannelList, _>(&area)
            .on::<nessa_contract_sessions::methods::ChannelIcon, _>(&area)
            .on::<nessa_contract_sessions::methods::ChannelSetCoordinator, _>(&area)
            .on::<nessa_contract_sessions::methods::ChannelSetDefaults, _>(&area)
            .on::<nessa_contract_sessions::methods::ChannelSetHome, _>(&area)
            .on::<nessa_contract_sessions::methods::ChannelFolderPack, _>(&area)
            .on::<nessa_contract_sessions::methods::ChannelFolderRead, _>(&area)
            .on::<nessa_contract_sessions::methods::ChannelFolderSeed, _>(&area)
    }
}
