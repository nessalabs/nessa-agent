use async_trait::async_trait;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use nessa_auth_ports::domain::Owner;
use nessa_contract_sessions::methods::{
    ProjectsCreate, ProjectsGetIcon, ProjectsList, ProjectsPackFolder, ProjectsReadFolderPack,
    ProjectsSetCoordinator, ProjectsSetDefaults, ProjectsSetHome, ProjectsSetOwnBranches,
    ProjectsWriteFolderPack,
};
use nessa_contract_sessions::shapes::{
    Project as WireProject, ProjectFolderPack as WirePack, ProjectsCreateParams,
    ProjectsCreateResult, ProjectsGetIconParams, ProjectsGetIconResult, ProjectsListParams,
    ProjectsListResult, ProjectsPackFolderParams, ProjectsPackFolderResult,
    ProjectsReadFolderPackParams, ProjectsReadFolderPackResult, ProjectsSetCoordinatorParams,
    ProjectsSetCoordinatorResult, ProjectsSetDefaultsParams, ProjectsSetDefaultsResult,
    ProjectsSetHomeParams, ProjectsSetHomeResult, ProjectsSetOwnBranchesParams,
    ProjectsSetOwnBranchesResult, ProjectsWriteFolderPackParams, ProjectsWriteFolderPackResult,
};
use nessa_conversation::application::{ConversationCaller, SeedChunk, SeedState};
use nessa_conversation::domain::{ChannelId, ChannelSwitch};
use nessa_gateway_frame::{AdmittedAs, Caller, Handle, Refused};
use nessa_product_values::{Method, ReadBack, SharedRefusal};
use nessa_session_view::domain::ConversationModelId;
use nessa_types::agents::AgentId;

use super::making::Wanted;
use super::{answers, fit, icon, request, NotDone, ProjectsArea};
use crate::door::{themselves, this_request};
use crate::failed::told;

type Answer<M> = Result<<M as Method>::Answer, Refused<<M as Method>::Error>>;

fn refused<E: ReadBack>(not_done: NotDone) -> Refused<E> {
    told(not_done.code.as_str(), None, not_done.applied)
}

fn invalid<E>() -> Refused<E> {
    Refused::Shared(SharedRefusal::InvalidRequest)
}

fn project<E>(id: &str) -> Result<ChannelId, Refused<E>> {
    ChannelId::new(id).map_err(|_| invalid())
}

impl ProjectsArea {
    fn whose<E: ReadBack>(&self, by: &ConversationCaller) -> Result<Owner, Refused<E>> {
        self.kept
            .whose(by)
            .map_err(|not_done| refused(not_done.before_the_work()))
    }

    async fn switched<E: ReadBack>(
        &self,
        by: &ConversationCaller,
        id: &str,
        switch: ChannelSwitch,
        on: bool,
    ) -> Result<WireProject, Refused<E>> {
        let set = self.kept.set_switch(by, &project(id)?, switch, on).await;
        set.map(|set| answers::placed(&set)).map_err(refused)
    }
}

#[async_trait]
impl Handle<ProjectsCreate> for ProjectsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ProjectsCreateParams,
    ) -> Answer<ProjectsCreate> {
        let is_app = matches!(caller.admitted_as(), AdmittedAs::App { .. });
        if is_app && params.issues.is_some() {
            return Err(Refused::Shared(SharedRefusal::NotAllowed));
        }
        let by = themselves(caller, params.request_id.clone());
        let project = request::project(&params).ok_or_else(invalid)?;
        let repository = request::repository(params.issues.as_ref()).ok_or_else(invalid)?;
        let whose = self.whose(&by)?;
        let owner = request::owner(&whose, params.owner.as_ref()).ok_or_else(invalid)?;
        let held = self.hold(caller.credential(), &owner).await;
        let _held = held.map_err(refused)?;
        let wanted = Wanted {
            by,
            owner,
            request_id: params.request_id,
            project,
            repository,
        };
        let made = self.make(wanted).await.map_err(refused)?;
        Ok(ProjectsCreateResult {
            project: answers::made(&made.project, &made.place),
            issues: made
                .issues
                .as_ref()
                .filter(|_| !is_app)
                .and_then(answers::issues),
        })
    }
}

#[async_trait]
impl Handle<ProjectsList> for ProjectsArea {
    async fn handle(&self, caller: &Caller, params: ProjectsListParams) -> Answer<ProjectsList> {
        let after = params.after.as_deref().map(project).transpose()?;
        if after.as_ref().is_some_and(ChannelId::is_default) {
            return Err(invalid());
        }
        let by = this_request(caller);
        let listing = self.kept.list(&by).await.map_err(refused)?;
        let rows = answers::listed(&listing, after.as_ref()).ok_or_else(invalid)?;
        let page: Result<ProjectsListResult, _> = fit::page(caller.frame(), rows);
        page.map_err(Refused::Shared)
    }
}

#[async_trait]
impl Handle<ProjectsGetIcon> for ProjectsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ProjectsGetIconParams,
    ) -> Answer<ProjectsGetIcon> {
        let project = project(&params.project_id)?;
        let by = this_request(caller);
        let icon = self.kept.icon(&by, &project, icon::fitted).await;
        Ok(ProjectsGetIconResult {
            icon: icon.map_err(refused)?,
        })
    }
}

#[async_trait]
impl Handle<ProjectsSetCoordinator> for ProjectsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ProjectsSetCoordinatorParams,
    ) -> Answer<ProjectsSetCoordinator> {
        let by = themselves(caller, params.request_id);
        let which = ChannelSwitch::Coordinator;
        let project = self.switched(&by, &params.project_id, which, params.on);
        Ok(ProjectsSetCoordinatorResult {
            project: project.await?,
        })
    }
}

#[async_trait]
impl Handle<ProjectsSetOwnBranches> for ProjectsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ProjectsSetOwnBranchesParams,
    ) -> Answer<ProjectsSetOwnBranches> {
        let by = themselves(caller, params.request_id);
        let which = ChannelSwitch::OwnBranches;
        let project = self.switched(&by, &params.project_id, which, params.on);
        Ok(ProjectsSetOwnBranchesResult {
            project: project.await?,
        })
    }
}

#[async_trait]
impl Handle<ProjectsSetDefaults> for ProjectsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ProjectsSetDefaultsParams,
    ) -> Answer<ProjectsSetDefaults> {
        let project = project(&params.project_id)?;
        let agent = AgentId::parse(&params.agent).ok_or_else(invalid)?;
        let model = ConversationModelId::new(params.model).map_err(|_| invalid())?;
        let by = themselves(caller, params.request_id);
        let set = self.kept.set_defaults(&by, &project, agent, model).await;
        Ok(ProjectsSetDefaultsResult {
            project: answers::placed(&set.map_err(refused)?),
        })
    }
}

#[async_trait]
impl Handle<ProjectsSetHome> for ProjectsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ProjectsSetHomeParams,
    ) -> Answer<ProjectsSetHome> {
        let project = project(&params.project_id)?;
        let home = match &params.home {
            Some(home) => Some(request::twin(home).ok_or_else(invalid)?),
            None => None,
        };
        let by = themselves(caller, params.request_id);
        let expected = params.if_revision;
        let set = self.kept.set_home(&by, &project, expected, home).await;
        Ok(ProjectsSetHomeResult {
            project: answers::placed(&set.map_err(refused)?),
        })
    }
}

#[async_trait]
impl Handle<ProjectsPackFolder> for ProjectsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ProjectsPackFolderParams,
    ) -> Answer<ProjectsPackFolder> {
        let project = project(&params.project_id)?;
        let by = themselves(caller, params.request_id);
        let pack = self.copies.pack(&by, &project).await.map_err(refused)?;
        Ok(ProjectsPackFolderResult {
            pack: WirePack {
                size: pack.size,
                digest: pack.digest,
                history: pack.history,
            },
        })
    }
}

#[async_trait]
impl Handle<ProjectsReadFolderPack> for ProjectsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ProjectsReadFolderPackParams,
    ) -> Answer<ProjectsReadFolderPack> {
        let project = project(&params.project_id)?;
        let by = this_request(caller);
        let (digest, offset) = (params.digest, params.offset);
        let part = self.copies.read(&by, &project, digest, offset).await;
        Ok(ProjectsReadFolderPackResult {
            data: STANDARD.encode(part.map_err(refused)?),
        })
    }
}

#[async_trait]
impl Handle<ProjectsWriteFolderPack> for ProjectsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ProjectsWriteFolderPackParams,
    ) -> Answer<ProjectsWriteFolderPack> {
        let project = project(&params.project_id)?;
        let size = params.size;
        let part = SeedChunk {
            digest: params.digest,
            size,
            offset: params.offset,
            data: STANDARD.decode(&params.data).map_err(|_| invalid())?,
        };
        let by = themselves(caller, params.request_id);
        let state = self.copies.seed(&by, &project, part).await;
        Ok(match state.map_err(refused)? {
            SeedState::Seeded => ProjectsWriteFolderPackResult {
                received: size,
                seeded: true,
            },
            SeedState::Receiving { received } => ProjectsWriteFolderPackResult {
                received,
                seeded: false,
            },
        })
    }
}
