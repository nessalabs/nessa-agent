use async_trait::async_trait;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use nessa_changes::application::FolderRefusal;
use nessa_contract_sessions::methods::{
    ProjectFilesGetBranch, ProjectFilesList, ProjectFilesRead, ProjectFilesSearch,
    ProjectsListBranches,
};
use nessa_contract_sessions::shapes::{
    ProjectFileErrorCode, ProjectFilesGetBranchParams, ProjectFilesGetBranchResult,
    ProjectFilesListParams, ProjectFilesReadParams, ProjectFilesReadResult,
    ProjectFilesSearchParams, ProjectsListBranchesParams,
};
use nessa_conversation::application::ConversationCaller;
use nessa_conversation::domain::ChannelId;
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_issues::domain::GithubRepo;
use nessa_product_values::{Method, ReadBack, SharedRefusal};

use super::{fit, FilesRefused, ProjectFilesArea};

type Answer<M> = Result<<M as Method>::Answer, Refused<<M as Method>::Error>>;

fn invalid<E>() -> Refused<E> {
    Refused::Shared(SharedRefusal::InvalidRequest)
}

fn this_request(caller: &Caller) -> ConversationCaller {
    ConversationCaller::signed_in(caller.session(), caller.frame().to_owned())
}

fn project<E>(id: &str) -> Result<ChannelId, Refused<E>> {
    ChannelId::new(id).map_err(|_| invalid())
}

fn refused<E: ReadBack>(refused: FilesRefused) -> Refused<E> {
    let code = match refused {
        FilesRefused::NoProject => ProjectFileErrorCode::ProjectNotFound,
        FilesRefused::Folder(FolderRefusal::NotFound) => ProjectFileErrorCode::PathNotFound,
        FilesRefused::Folder(FolderRefusal::NotAFolder) => ProjectFileErrorCode::NotAFolder,
        FilesRefused::Folder(FolderRefusal::NotARepository) => ProjectFileErrorCode::NotARepository,
        FilesRefused::Folder(FolderRefusal::Invalid) => return invalid(),
        FilesRefused::Folder(FolderRefusal::Unavailable) | FilesRefused::Unavailable => {
            return Refused::Shared(SharedRefusal::Unavailable)
        }
    };
    E::from_wire(code.as_str(), None).map_or(
        Refused::Shared(SharedRefusal::Unavailable),
        Refused::Because,
    )
}

#[async_trait]
impl Handle<ProjectFilesList> for ProjectFilesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ProjectFilesListParams,
    ) -> Answer<ProjectFilesList> {
        let project = project(&params.project_id)?;
        let by = this_request(caller);
        let after = params.after.as_deref();
        let listed = self.files.list(&by, &project, &params.path, after).await;
        fit::page(listed.map_err(refused)?).map_err(Refused::Shared)
    }
}

#[async_trait]
impl Handle<ProjectFilesSearch> for ProjectFilesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ProjectFilesSearchParams,
    ) -> Answer<ProjectFilesSearch> {
        let project = project(&params.project_id)?;
        let by = this_request(caller);
        let found = self.files.search(&by, &project, &params.words).await;
        Ok(fit::found(found.map_err(refused)?))
    }
}

#[async_trait]
impl Handle<ProjectFilesRead> for ProjectFilesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ProjectFilesReadParams,
    ) -> Answer<ProjectFilesRead> {
        let project = project(&params.project_id)?;
        let (offset, most) = (params.offset, params.max_bytes);
        let by = this_request(caller);
        let read = self
            .files
            .read(&by, &project, &params.path, offset, most)
            .await;
        let mut answer = ProjectFilesReadResult {
            state: "missing".to_owned(),
            size: 0,
            offset,
            version: String::new(),
            data: None,
        };
        if let Some(part) = read.map_err(refused)? {
            answer.state = match &part.data {
                Some(_) => "ready",
                None => "binary",
            }
            .to_owned();
            answer.size = part.size;
            answer.version = part.version;
            answer.data = part.data.map(|bytes| STANDARD.encode(bytes));
        }
        Ok(answer)
    }
}

#[async_trait]
impl Handle<ProjectFilesGetBranch> for ProjectFilesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ProjectFilesGetBranchParams,
    ) -> Answer<ProjectFilesGetBranch> {
        let project = project(&params.project_id)?;
        let found = self.files.branch(&this_request(caller), &project).await;
        let found = found.map_err(refused)?;
        Ok(ProjectFilesGetBranchResult {
            branch: found.branch,
            repository: found
                .repositories
                .iter()
                .find_map(|name| GithubRepo::parse(name).ok())
                .map(|name| name.to_string()),
        })
    }
}

#[async_trait]
impl Handle<ProjectsListBranches> for ProjectFilesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ProjectsListBranchesParams,
    ) -> Answer<ProjectsListBranches> {
        let project = project(&params.project_id)?;
        let found = self.files.branches(&this_request(caller), &project).await;
        Ok(fit::branches(found.map_err(refused)?))
    }
}
