use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth::domain::Owner;
use nessa_contract_sessions::methods::names;
use nessa_contract_sessions::shapes::ProjectIcon;
use nessa_conversation::application::{
    ChannelError, ChannelListing, ConversationCaller, ConversationService, CopyRefusal, FolderPack,
    PlacedChannel, SeedChunk, SeedState,
};

use nessa_conversation::domain::{Channel, ChannelId, ChannelPlace, ChannelRequest, ChannelTwin};
use nessa_issues::application::{IssueSources, SourceKind, SourceRefused, SourceView};
use nessa_issues::domain::{GithubRepo, ProjectId};
use nessa_session_view::domain::ConversationModelId;
use nessa_types::agents::AgentId;

use crate::projects::{
    FitIcon, FolderCopies, IssueOrigins, KeptProjects, MadeProjects, NotDone, Turn,
};

pub struct ServiceProjects(pub ConversationService);

fn not_done(method: &'static str) -> impl Fn(ChannelError) -> NotDone {
    move |error| {
        let not_done = NotDone::from(error);
        tracing::info!(
            method,
            code = not_done.code.as_str(),
            "channel command refused"
        );
        not_done
    }
}

fn not_seeded(error: ChannelError) -> NotDone {
    let unpacked = matches!(error, ChannelError::Copy(CopyRefusal::TooLarge));
    let not_done = not_done(names::PROJECTS_WRITE_FOLDER_PACK)(error);
    if unpacked {
        not_done.after_the_work()
    } else {
        not_done
    }
}

impl ServiceProjects {
    async fn placed(
        &self,
        method: &'static str,
        project: Channel,
    ) -> Result<PlacedChannel, NotDone> {
        let place = self.0.channel_place(&project).await;
        let place = place.map_err(|error| not_done(method)(error).after_the_work())?;
        Ok(PlacedChannel::Made(Box::new(project), place))
    }
}

#[async_trait]
impl KeptProjects for ServiceProjects {
    fn whose(&self, by: &ConversationCaller) -> Result<Owner, NotDone> {
        self.0
            .catalogue_owner(by)
            .map_err(|error| ChannelError::from(error).into())
    }

    async fn list(&self, by: &ConversationCaller) -> Result<ChannelListing, NotDone> {
        self.0
            .list_channels(by)
            .await
            .map_err(not_done(names::PROJECTS_LIST))
    }

    async fn icon(
        &self,
        by: &ConversationCaller,
        project: &ChannelId,
        fit: FitIcon,
    ) -> Result<Option<ProjectIcon>, NotDone> {
        self.0
            .channel_icon(by, project, fit)
            .await
            .map_err(not_done(names::PROJECTS_GET_ICON))
    }

    async fn set_coordinator(
        &self,
        by: &ConversationCaller,
        project: &ChannelId,
        on: bool,
    ) -> Result<PlacedChannel, NotDone> {
        const METHOD: &str = names::PROJECTS_SET_COORDINATOR;
        if project.is_default() {
            let default = self.0.set_default_coordinator(by, on).await;
            return default
                .map(PlacedChannel::Default)
                .map_err(not_done(METHOD));
        }
        let set = self.0.set_channel_coordinator(by, project, on).await;
        self.placed(METHOD, set.map_err(not_done(METHOD))?).await
    }

    async fn set_defaults(
        &self,
        by: &ConversationCaller,
        project: &ChannelId,
        agent: AgentId,
        model: ConversationModelId,
    ) -> Result<PlacedChannel, NotDone> {
        const METHOD: &str = names::PROJECTS_SET_DEFAULTS;
        let set = self.0.set_channel_defaults(by, project, agent, model).await;
        self.placed(METHOD, set.map_err(not_done(METHOD))?).await
    }

    async fn set_home(
        &self,
        by: &ConversationCaller,
        project: &ChannelId,
        expected_version: u64,
        home: Option<ChannelTwin>,
    ) -> Result<PlacedChannel, NotDone> {
        self.0
            .set_channel_home(by, project, expected_version, home)
            .await
            .map_err(not_done(names::PROJECTS_SET_HOME))
    }
}

#[async_trait]
impl MadeProjects for ServiceProjects {
    fn id(&self, by: &ConversationCaller, owner: &Owner, request_id: &str) -> ChannelId {
        ConversationService::channel_id(by, owner, request_id)
    }

    fn offers(&self, agent: AgentId) -> bool {
        self.0.offers_agent(agent)
    }

    async fn made_before(
        &self,
        by: &ConversationCaller,
        owner: &Owner,
        request_id: &str,
    ) -> Result<bool, NotDone> {
        let made = self.0.made_channel(by, owner, request_id).await;
        made.map_err(not_done(names::PROJECTS_CREATE))
    }

    async fn make(
        &self,
        by: ConversationCaller,
        owner: Owner,
        request_id: String,
        asked: ChannelRequest,
    ) -> Result<Channel, NotDone> {
        self.0
            .create_channel(by, owner, request_id, asked)
            .await
            .map_err(not_done(names::PROJECTS_CREATE))
    }

    async fn place_of(&self, project: &Channel) -> Result<ChannelPlace, NotDone> {
        self.0
            .channel_place(project)
            .await
            .map_err(not_done(names::PROJECTS_CREATE))
    }
}

#[async_trait]
impl FolderCopies for ServiceProjects {
    async fn pack(
        &self,
        by: &ConversationCaller,
        project: &ChannelId,
    ) -> Result<FolderPack, NotDone> {
        self.0
            .pack_channel_folder(by, project)
            .await
            .map_err(not_done(names::PROJECTS_PACK_FOLDER))
    }

    async fn read(
        &self,
        by: &ConversationCaller,
        project: &ChannelId,
        digest: String,
        offset: u64,
    ) -> Result<Vec<u8>, NotDone> {
        self.0
            .read_channel_pack(by, project, digest, offset)
            .await
            .map_err(not_done(names::PROJECTS_READ_FOLDER_PACK))
    }

    async fn seed(
        &self,
        by: &ConversationCaller,
        project: &ChannelId,
        part: SeedChunk,
    ) -> Result<SeedState, NotDone> {
        self.0
            .seed_channel_folder(by, project, part)
            .await
            .map_err(not_seeded)
    }
}

pub struct SourcesOfIssues(pub Arc<IssueSources>);

fn issues_of(project: &ChannelId) -> Result<ProjectId, SourceRefused> {
    ProjectId::new(project.as_str()).map_err(|_| SourceRefused::Unavailable)
}

#[async_trait]
impl IssueOrigins for SourcesOfIssues {
    async fn turn(&self, owner: &Owner, project: &ChannelId) -> Option<Turn> {
        let project = issues_of(project).ok()?;
        Some(Box::new(self.0.making(owner.clone(), project).await))
    }

    async fn set_aside(
        &self,
        owner: &Owner,
        project: &ChannelId,
        repository: &GithubRepo,
    ) -> Result<SourceKind, SourceRefused> {
        let project = issues_of(project)?;
        let kept = self.0.put_pending(owner.clone(), project, repository).await;
        kept.map(|view| view.kind)
    }

    async fn let_go(&self, owner: &Owner, project: &ChannelId) -> Result<(), SourceRefused> {
        let project = issues_of(project)?;
        self.0.drop_pending(owner.clone(), project).await
    }

    async fn arm(
        &self,
        owner: &Owner,
        project: &ChannelId,
        kind: SourceKind,
    ) -> Option<SourceView> {
        let project = issues_of(project).ok()?;
        self.0.arm_made(owner.clone(), project, kind).await.ok()
    }

    async fn view(&self, owner: &Owner, project: &ChannelId) -> Option<SourceView> {
        let project = issues_of(project).ok()?;
        self.0.view(owner.clone(), project).await.ok()
    }
}

#[cfg(test)]
mod tests {
    use nessa_product_values::Applied;

    use super::*;

    #[test]
    fn spec_sessarea_065_a_folder_too_large_once_unpacked_may_have_left_something() {
        for (refusal, applied) in [
            (CopyRefusal::TooLarge, Applied::Unknown),
            (CopyRefusal::Mismatch, Applied::Unknown),
            (CopyRefusal::Unavailable, Applied::Unknown),
            (CopyRefusal::Invalid, Applied::No),
        ] {
            let error = ChannelError::Copy(refusal);
            assert_eq!(not_seeded(error).applied, applied, "{refusal:?}");
        }
    }
}
