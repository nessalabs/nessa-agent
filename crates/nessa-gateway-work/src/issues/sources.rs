use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth_ports::domain::Owner;
use nessa_contract_work::methods::{
    IssuesGetSource, IssuesGetSourceError, IssuesSetSource, IssuesSetSourceError, IssuesSyncSource,
    IssuesSyncSourceError,
};
use nessa_contract_work::shapes::{
    IssueErrorCode, IssueSourceResult, IssuesGetSourceParams, IssuesSetSourceParams,
    IssuesSyncSourceParams, IssuesSyncSourceResult,
};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_issues::application::{IssueSources, SourceKind, SourceRefused};
use nessa_issues::domain::ProjectId;
use nessa_issues_wire::{repository, source_error_code, source_result, sync_status, Malformed};
use nessa_product_values::Method;
use nessa_product_values::SharedRefusal;
use uuid::Uuid;

use super::refusals::{malformed, refused, unsure, Told};
use super::trackers::{turned_down, Selected, Standstill};
use super::{IssuesArea, Opened};

type Change = Result<IssueSourceResult, Refused<IssuesSetSourceError>>;

fn unchanged<E: Told>(refusal: SourceRefused) -> Refused<E> {
    let told = refused(source_error_code(refusal));
    match refusal {
        SourceRefused::Unavailable => unsure(told),
        SourceRefused::NotExternal
        | SourceRefused::Pending
        | SourceRefused::Stale
        | SourceRefused::Source(_) => told,
    }
}

fn unread<E: Told>(refusal: SourceRefused) -> Refused<E> {
    refused(source_error_code(refusal))
}

impl Opened<'_> {
    fn sources<E: Told>(&self) -> Result<Arc<IssueSources>, Refused<E>> {
        let sources = self.issues.sources().cloned();
        sources.ok_or_else(|| refused(IssueErrorCode::Unavailable))
    }

    fn is_their_own(&self) -> bool {
        let themselves = Owner::person(
            self.caller.organization().clone(),
            self.caller.principal().clone(),
        );
        self.board.owner == themselves
    }

    async fn sourced<E: Told>(
        &self,
        sources: &IssueSources,
        named: &str,
    ) -> Result<ProjectId, Refused<E>> {
        let project = ProjectId::new(named).map_err(|_| malformed(Malformed))?;
        let owner = self.board.owner.clone();
        if self.shows(&project).await.map_err(refused)? {
            sources.arm(owner, project.clone()).await.map_err(unread)?;
            return Ok(project);
        }
        match sources.pending(owner, project.clone()).await {
            Ok(true) => Ok(project),
            Ok(false) => Err(refused(IssueErrorCode::NotAllowed)),
            Err(refusal) => Err(unread(refusal)),
        }
    }

    async fn change_provider(
        &self,
        sources: Arc<IssueSources>,
        project: ProjectId,
        registration: Option<Uuid>,
        version: u64,
        standstill: Standstill,
    ) -> Change {
        let owner = self.board.owner.clone();
        let changed = project.clone();
        let view = tokio::spawn(async move {
            let Standstill {
                access: _access,
                steady,
            } = standstill;
            let _turn = sources.making(owner.clone(), changed.clone()).await;
            match registration {
                Some(id) => {
                    sources
                        .select_provider(owner, changed, id, version, &steady)
                        .await
                }
                None => {
                    sources
                        .set(owner, changed, None, Some(version), &steady)
                        .await
                }
            }
        })
        .await
        .map_err(|_| Refused::UnknownShared(SharedRefusal::Unavailable))?
        .map_err(unchanged)?;
        Ok(source_result(&project, &view))
    }
}

#[async_trait]
impl Handle<IssuesGetSource> for IssuesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: IssuesGetSourceParams,
    ) -> Result<IssueSourceResult, Refused<IssuesGetSourceError>> {
        let (opened, _held) = self
            .open(IssuesGetSource::NAME, caller, params.owner.as_ref())
            .await?;
        let sources = opened.sources()?;
        let project = opened.sourced(&sources, &params.project_id).await?;
        let view = sources
            .view(opened.board.owner.clone(), project.clone())
            .await
            .map_err(unread)?;
        let mut answer = source_result(&project, &view);
        if params.owner.is_none() && opened.is_their_own() {
            answer.available_provider = self.trackers.on_offer(caller, &project, &view).await;
        }
        Ok(answer)
    }
}

#[async_trait]
impl Handle<IssuesSetSource> for IssuesArea {
    async fn handle(&self, caller: &Caller, params: IssuesSetSourceParams) -> Change {
        if params.source.kind == "provider" {
            return self.choose_provider(caller, params).await;
        }
        let repository = repository(&params.source).map_err(malformed)?;
        let (opened, _held) = self
            .open(IssuesSetSource::NAME, caller, params.owner.as_ref())
            .await?;
        let sources = opened.sources()?;
        let steady = self.moves.steady().await;
        let project = opened.sourced(&sources, &params.project_id).await?;
        let owner = opened.board.owner.clone();
        let current = sources
            .view(owner.clone(), project.clone())
            .await
            .map_err(unread)?;
        let version = current.row.as_ref().map_or(0, |row| row.version);
        if params
            .if_source_revision
            .is_some_and(|named| named != version)
        {
            return Err(refused(IssueErrorCode::RevisionMoved));
        }
        if matches!(current.kind, SourceKind::Provider(_)) {
            if repository.is_some() || !opened.is_their_own() {
                return Err(refused(IssueErrorCode::NotAllowed));
            }
            let version = params
                .if_source_revision
                .ok_or_else(|| refused(IssueErrorCode::RevisionMoved))?;
            drop(steady);
            let standstill = self
                .trackers
                .release(caller, &project, version)
                .await
                .map_err(turned_down)?;
            return opened
                .change_provider(sources, project, None, version, standstill)
                .await;
        }
        let view = sources
            .set(
                owner,
                project.clone(),
                repository,
                params.if_source_revision,
                &steady,
            )
            .await
            .map_err(unchanged)?;
        Ok(source_result(&project, &view))
    }
}

impl IssuesArea {
    async fn choose_provider(&self, caller: &Caller, params: IssuesSetSourceParams) -> Change {
        let (Some(version), Some(provider), None) = (
            params.if_source_revision,
            params.source.provider_id.as_deref(),
            params.source.repository.as_deref(),
        ) else {
            return Err(malformed(Malformed));
        };
        let (opened, _held) = self
            .open(IssuesSetSource::NAME, caller, params.owner.as_ref())
            .await?;
        let sources = opened.sources()?;
        if !opened.is_their_own() {
            return Err(refused(IssueErrorCode::NotAllowed));
        }
        let Selected {
            project,
            registration,
            standstill,
        } = self
            .trackers
            .select(caller, &params.project_id, provider, version)
            .await
            .map_err(turned_down)?;
        opened
            .change_provider(sources, project, Some(registration), version, standstill)
            .await
    }
}

#[async_trait]
impl Handle<IssuesSyncSource> for IssuesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: IssuesSyncSourceParams,
    ) -> Result<IssuesSyncSourceResult, Refused<IssuesSyncSourceError>> {
        let (opened, _held) = self
            .open(IssuesSyncSource::NAME, caller, params.owner.as_ref())
            .await?;
        let sources = opened.sources()?;
        if params.if_source_revision.is_some() {
            let status = self.trackers.sync(caller, &params).await;
            let status = status.map_err(turned_down)?;
            return Ok(IssuesSyncSourceResult { status });
        }
        let _steady = self.moves.steady().await;
        let project = opened.sourced(&sources, &params.project_id).await?;
        let view = sources
            .sync(opened.board.owner.clone(), project)
            .await
            .map_err(unchanged)?;
        Ok(IssuesSyncSourceResult {
            status: sync_status(&view),
        })
    }
}
