mod conversations;
mod links;
mod refusals;

use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth::domain::CredentialId;
use nessa_contract_people::methods::{
    FolderAsksAnswer, LinkedFoldersAdd, LinkedFoldersList, LinkedFoldersRemove,
};
use nessa_contract_people::methods::{FolderGrantsList, FolderGrantsRevoke, FolderGrantsSet};
use nessa_contract_people::methods::{
    FolderGrantsListError, FolderGrantsRevokeError, FolderGrantsSetError,
};
use nessa_contract_people::{
    limits::MAX_LISTED_DIRECTORY_GRANTS,
    shapes::{
        DirectoryCapability as Wire, DirectoryGrant, FolderGrantsListParams,
        FolderGrantsListResult, FolderGrantsRevokeParams, FolderGrantsRevokeResult,
        FolderGrantsSetParams, FolderGrantsSetResult,
    },
};
use nessa_conversation::application::{DirectoryTarget, FolderGrantError, ReceiverAuthority};
use nessa_conversation::domain::{
    DirectoryCapability, DirectoryConstraint, DirectorySubject, DirectorySubjectKind,
};
use nessa_gateway_frame::{page, Caller, Handle, Refused, Routes};
use nessa_product_values::SharedRefusal;
use nessa_protocol::protocol::LISTED_ROOM_BYTES;

use crate::groups::WhoReaches;
use crate::pairing::binding;
pub use links::LinkedFolders;
use refusals::{FromFolders, NamesADevice};

pub struct FolderAsk<'a> {
    pub caller: &'a Caller,
    pub request: String,
    pub paired: bool,
}

#[async_trait]
pub trait FolderGrants: Send + Sync {
    async fn share(
        &self,
        ask: FolderAsk<'_>,
        receiver: &str,
        target: DirectoryTarget,
        path: String,
        capabilities: Vec<DirectoryCapability>,
    ) -> Result<u64, FolderGrantError>;

    async fn revoke(
        &self,
        ask: FolderAsk<'_>,
        receiver: &str,
        target: DirectoryTarget,
    ) -> Result<Option<u64>, FolderGrantError>;

    async fn list(
        &self,
        ask: FolderAsk<'_>,
    ) -> Result<Vec<(DirectorySubject, DirectoryConstraint)>, FolderGrantError>;
}

pub struct FoldersArea {
    pub grants: Option<Arc<dyn FolderGrants>>,
    pub links: Option<Arc<dyn LinkedFolders>>,
    pub devices: Option<Arc<dyn ReceiverAuthority>>,
    pub reaches: Option<Arc<dyn WhoReaches>>,
}

impl FoldersArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<FolderGrantsSet, _>(&area)
            .on::<FolderGrantsRevoke, _>(&area)
            .on::<FolderGrantsList, _>(&area)
            .on::<LinkedFoldersAdd, _>(&area)
            .on::<LinkedFoldersRemove, _>(&area)
            .on::<LinkedFoldersList, _>(&area)
            .on::<FolderAsksAnswer, _>(&area)
    }

    fn grants<E: FromFolders>(&self) -> Result<&dyn FolderGrants, Refused<E>> {
        let grants = self.grants.as_deref();
        grants.ok_or(Refused::Shared(SharedRefusal::Unavailable))
    }

    fn reaches_may_have_changed(&self) {
        if let Some(reaches) = &self.reaches {
            reaches.may_have_changed();
        }
    }

    async fn ask<'a, E>(
        &self,
        caller: &'a Caller,
        request: String,
    ) -> Result<FolderAsk<'a>, Refused<E>> {
        let binding = match self.devices.as_deref() {
            Some(devices) => binding(devices, caller).await?,
            None => None,
        };
        Ok(FolderAsk {
            caller,
            request,
            paired: binding.is_some(),
        })
    }

    async fn device<E: NamesADevice>(
        &self,
        caller: &Caller,
        credential: &str,
    ) -> Result<(String, DirectoryTarget), Refused<E>> {
        let not_paired = Refused::Because(E::NOT_PAIRED);
        let Some(devices) = &self.devices else {
            return Err(not_paired);
        };
        let credential = CredentialId::new(credential).map_err(|_| invalid())?;
        let binding = devices.resolve(&credential).await;
        let binding = binding.map_err(|_| Refused::Shared(SharedRefusal::Unavailable))?;
        let binding = binding.ok_or(not_paired)?;
        let target = DirectoryTarget {
            owned: &binding.owner_id == caller.principal()
                && &binding.organization_id == caller.organization(),
            active: binding.active,
        };
        Ok((binding.receiver_id, target))
    }
}

#[async_trait]
impl Handle<FolderGrantsSet> for FoldersArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: FolderGrantsSetParams,
    ) -> Result<FolderGrantsSetResult, Refused<FolderGrantsSetError>> {
        let grants = self.grants()?;
        let ask = self.ask(caller, params.request_id).await?;
        let (receiver, target) = self.device(caller, &params.credential_id).await?;
        let capabilities = params
            .capabilities
            .into_iter()
            .map(|capability| match capability {
                Wire::Read => DirectoryCapability::Read,
                Wire::Write => DirectoryCapability::Write,
            });
        let capabilities = capabilities.collect();
        let shared = grants.share(ask, &receiver, target, params.path, capabilities);
        let shared = shared.await.map_err(FolderGrantsSetError::asked);
        if matches!(
            shared,
            Ok(_) | Err(Refused::Unknown(_) | Refused::UnknownShared(_))
        ) {
            self.reaches_may_have_changed();
        }
        let revision = shared?;
        Ok(FolderGrantsSetResult { revision })
    }
}

#[async_trait]
impl Handle<FolderGrantsRevoke> for FoldersArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: FolderGrantsRevokeParams,
    ) -> Result<FolderGrantsRevokeResult, Refused<FolderGrantsRevokeError>> {
        let grants = self.grants()?;
        let ask = self.ask(caller, params.request_id).await?;
        let (receiver, target) = self.device(caller, &params.credential_id).await?;
        let revoked = grants.revoke(ask, &receiver, target).await;
        let revoked = revoked.map_err(FolderGrantsRevokeError::asked);
        if matches!(
            revoked,
            Ok(Some(_)) | Err(Refused::Unknown(_) | Refused::UnknownShared(_))
        ) {
            self.reaches_may_have_changed();
        }
        let revision = revoked?;
        Ok(FolderGrantsRevokeResult { revision })
    }
}

#[async_trait]
impl Handle<FolderGrantsList> for FoldersArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: FolderGrantsListParams,
    ) -> Result<FolderGrantsListResult, Refused<FolderGrantsListError>> {
        let after = params.after.as_deref();
        if after.is_some_and(|after| !is_a_key(after)) {
            return Err(invalid());
        }
        let grants = self.grants()?;
        let ask = self.ask(caller, caller.frame().to_owned()).await?;
        let rows = grants.list(ask).await;
        let rows = rows.map_err(FolderGrantsListError::asked)?;
        let rows = rows.into_iter().map(|(subject, constraint)| {
            let revision = u64::try_from(constraint.revision());
            let revision = revision.map_err(|_| FolderGrantError::Unavailable)?;
            Ok((key(&subject), row(&subject, revision, constraint)))
        });
        let rows = rows.collect::<Result<_, _>>();
        let rows = rows.map_err(FolderGrantsListError::asked)?;
        let page = page(rows, after, MAX_LISTED_DIRECTORY_GRANTS, LISTED_ROOM_BYTES);
        let (items, next) = page.ok_or(Refused::Shared(SharedRefusal::TooLarge))?;
        Ok(FolderGrantsListResult { items, next })
    }
}

fn key(subject: &DirectorySubject) -> String {
    let kind = match subject.kind() {
        DirectorySubjectKind::Principal => "p",
        DirectorySubjectKind::Receiver => "r",
        DirectorySubjectKind::Project => "j",
    };
    format!("{kind}:{}", subject.id())
}

fn is_a_key(after: &str) -> bool {
    let (kind, id) = match after.split_once(':') {
        Some(("p", id)) => (DirectorySubjectKind::Principal, id),
        Some(("r", id)) => (DirectorySubjectKind::Receiver, id),
        _ => return false,
    };
    DirectorySubject::new(kind, id.to_owned()).is_ok()
}

fn row(
    subject: &DirectorySubject,
    revision: u64,
    constraint: DirectoryConstraint,
) -> DirectoryGrant {
    let (path, capabilities) = match constraint {
        DirectoryConstraint::Live {
            resource, grant, ..
        } => {
            let held = grant.capabilities();
            let every = [
                (DirectoryCapability::Read, Wire::Read),
                (DirectoryCapability::Write, Wire::Write),
            ];
            let every = every.into_iter().filter(|(one, _)| held.contains(*one));
            let path = resource.canonical_path().to_owned();
            (Some(path), every.map(|(_, wire)| wire).collect())
        }
        DirectoryConstraint::Revoked { .. } => (None, Vec::new()),
    };
    DirectoryGrant {
        receiver_id: subject.id().to_owned(),
        revision,
        path,
        capabilities,
    }
}

fn invalid<E>() -> Refused<E> {
    Refused::Shared(SharedRefusal::InvalidRequest)
}
