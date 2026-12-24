use nessa_auth::application::ports::AccessHold;
use nessa_auth::domain::{CredentialId, Owner, OwnerRef};
use nessa_conversation::application::{ChannelError, ConversationCaller};
use nessa_conversation::domain::{Channel, ChannelId, ChannelPlace, ChannelRequest};
use nessa_issues::application::{SourceError, SourceKind, SourceRefused, SourceView};
use nessa_issues::domain::GithubRepo;
use nessa_product_values::shapes::ChannelErrorCode;
use nessa_product_values::Applied;

use super::{NotDone, ProjectsArea};

pub(super) struct Wanted {
    pub by: ConversationCaller,
    pub owner: Owner,
    pub request_id: String,
    pub project: ChannelRequest,
    pub repository: Option<GithubRepo>,
}

pub(super) struct Made {
    pub project: Channel,
    pub place: ChannelPlace,
    pub issues: Option<SourceView>,
}

fn not_set_aside(refused: SourceRefused) -> NotDone {
    use ChannelErrorCode as Code;
    let (code, applied) = match refused {
        SourceRefused::Source(SourceError::NotFound) => {
            (Code::ChannelIssuesSourceNotFound, Applied::No)
        }
        SourceRefused::Source(SourceError::NotConnected) => {
            (Code::ChannelIssuesSourceNotConnected, Applied::No)
        }
        SourceRefused::Source(SourceError::Unauthorized) => {
            (Code::ChannelIssuesSourceUnauthorized, Applied::No)
        }
        SourceRefused::Source(SourceError::Unreachable | SourceError::RateLimited) => {
            (Code::ChannelIssuesSourceUnreachable, Applied::No)
        }
        SourceRefused::NotExternal
        | SourceRefused::Pending
        | SourceRefused::Stale
        | SourceRefused::Unavailable => (Code::ChannelStorageUnavailable, Applied::Unknown),
    };
    NotDone { code, applied }
}

impl ProjectsArea {
    pub(super) async fn hold(
        &self,
        credential: &CredentialId,
        owner: &Owner,
    ) -> Result<Option<AccessHold>, NotDone> {
        if matches!(owner.subject(), OwnerRef::Person(_)) {
            return Ok(None);
        }
        let not_held = || NotDone::from(ChannelError::Unavailable).before_the_work();
        let teams = self.teams.as_ref().ok_or_else(not_held)?;
        teams
            .hold(credential)
            .await
            .map(Some)
            .map_err(|_| not_held())
    }

    pub(super) async fn make(&self, wanted: Wanted) -> Result<Made, NotDone> {
        let Wanted {
            by,
            owner,
            request_id,
            project,
            repository,
        } = wanted;
        let id = self.made.id(&owner, &request_id);
        let _turn = match &self.issues {
            Some(issues) => issues.turn(&owner, &id).await,
            None => None,
        };
        let made_before = self.made.made_before(&owner, &request_id).await;
        let made_before = made_before.map_err(NotDone::before_the_work)?;
        if !made_before && !self.made.offers(project.defaults.agent) {
            return Err(ChannelError::InvalidInput.into());
        }
        let set_aside = match repository.filter(|_| !made_before) {
            Some(repository) => Some(self.set_aside(&owner, &id, &repository).await?),
            None => None,
        };
        let made = self.made.make(by, owner.clone(), request_id, project).await;
        let project = match made {
            Ok(project) => project,
            Err(not_made) if set_aside.is_some() => {
                return Err(self.let_go(&owner, &id, not_made).await);
            }
            Err(not_made) => return Err(not_made),
        };
        let issues = self.armed(&owner, project.id(), set_aside).await;
        let place = self.made.place_of(&project).await;
        Ok(Made {
            place: place.map_err(NotDone::after_the_work)?,
            project,
            issues,
        })
    }

    async fn set_aside(
        &self,
        owner: &Owner,
        project: &ChannelId,
        repository: &GithubRepo,
    ) -> Result<SourceKind, NotDone> {
        let issues = self.issues.as_ref().ok_or(NotDone {
            code: ChannelErrorCode::ChannelIssuesSourceUnreachable,
            applied: Applied::No,
        })?;
        issues
            .set_aside(owner, project, repository)
            .await
            .map_err(not_set_aside)
    }

    async fn let_go(&self, owner: &Owner, project: &ChannelId, not_made: NotDone) -> NotDone {
        let Some(issues) = &self.issues else {
            return not_made;
        };
        match issues.let_go(owner, project).await {
            Ok(()) => not_made,
            Err(_) => not_made.after_the_work(),
        }
    }

    async fn armed(
        &self,
        owner: &Owner,
        project: &ChannelId,
        set_aside: Option<SourceKind>,
    ) -> Option<SourceView> {
        let issues = self.issues.as_ref()?;
        match set_aside {
            Some(kind) => issues.arm(owner, project, kind).await,
            None => issues.view(owner, project).await,
        }
    }
}
