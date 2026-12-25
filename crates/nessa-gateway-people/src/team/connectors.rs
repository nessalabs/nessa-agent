use std::time::Duration;

use async_trait::async_trait;
use nessa_auth::domain::GroupId;
use nessa_contract_people::methods::{
    ConnectorsAuthorize, ConnectorsCreate, ConnectorsDelete, ConnectorsList, ConnectorsRevoke,
};
use nessa_contract_people::methods::{
    ConnectorsAuthorizeError, ConnectorsCreateError, ConnectorsDeleteError, ConnectorsListError,
    ConnectorsRevokeError,
};
use nessa_contract_people::shapes::{
    ConnectorChangeResult, ConnectorKind as WireKind, ConnectorRefParams,
    ConnectorsAuthorizeResult, ConnectorsCreateParams, ConnectorsListParams, ConnectorsListResult,
};
use nessa_deployment_core::Revision;
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_github_access::InstallationFailure;
use nessa_mcp_authorization::application::team_connectors::{
    ConnectorChange, ConnectorId, ConnectorKind, ConnectorName, TeamConnector,
};
use nessa_mcp_authorization::application::team_owner::{
    TeamAuthorizeRefusal, TeamConnectorStatus, TeamRevoke,
};
use nessa_product_values::SharedRefusal;

use super::refusals::FromTeam;
use super::sign_ins::ConnectorSignIns;
use super::wire::{authorized, connector, owner_filter};
use super::{id_entropy, initiator, well_formed, TeamArea};

const REMOVE_ATTEMPTS: u32 = 4;
const REMOVE_BACKOFF: Duration = Duration::from_millis(250);

impl TeamArea {
    fn sign_ins<E: FromTeam>(&self) -> Result<&dyn ConnectorSignIns, Refused<E>> {
        let sign_ins = self.sign_ins.as_deref();
        sign_ins.ok_or(Refused::nothing_done(E::UNAVAILABLE))
    }

    async fn status(&self, caller: &Caller, connector: &TeamConnector) -> TeamConnectorStatus {
        match (&self.sign_ins, &connector.kind) {
            (Some(sign_ins), _) => sign_ins.status(caller.organization(), connector).await,
            (None, ConnectorKind::RemoteMcp { .. }) => TeamConnectorStatus::Unavailable,
            (None, ConnectorKind::GithubApp { .. }) => TeamConnectorStatus::NotRequired,
        }
    }

    async fn installed(
        &self,
        caller: &Caller,
        id: &ConnectorId,
        owner: &GroupId,
        installation: u64,
    ) -> Result<ConnectorKind, Refused<ConnectorsCreateError>> {
        use ConnectorsCreateError as Code;
        let refused = Code::refused;
        let registry = self.registry()?;
        let asking = self.asking(caller).await?;
        let made = registry.connector_made(asking.who(), id).await;
        if let Some(made) = made.map_err(refused)? {
            return match made.kind {
                ConnectorKind::GithubApp {
                    installation: kept, ..
                } if kept == installation => Ok(made.kind),
                _ => Err(Refused::Shared(SharedRefusal::RequestReused)),
            };
        }
        let allowed = registry.may_connect_github(asking.who(), id, owner);
        allowed.await.map_err(refused)?;
        let github = self.github.as_deref();
        let github = github.ok_or(Refused::Because(Code::GithubAppUnavailable))?;
        let installed = github.installed(installation).await;
        installed.map_err(|failure| {
            Refused::Because(match failure {
                InstallationFailure::NotRegistered => Code::GithubAppNotRegistered,
                InstallationFailure::UnknownInstallation => Code::GithubInstallationUnknown,
                InstallationFailure::Unavailable => Code::GithubAppUnavailable,
            })
        })
    }

    async fn change_connector<E: FromTeam>(
        &self,
        caller: &Caller,
        request: String,
        revision: u64,
        change: ConnectorChange,
    ) -> Result<ConnectorChangeResult, Refused<E>> {
        let registry = self.registry()?;
        let _still_a_member = self.membership_held(caller).await?;
        let asking = self.asking(caller).await?;
        let connector_id = change.connector().as_str().to_owned();
        let expected = Revision::new(revision);
        let applied = registry.change_connector(asking.who(), expected, &request, change);
        let applied = applied.await.map_err(E::refused)?;
        Ok(ConnectorChangeResult {
            request_id: request,
            applied: applied.applied,
            revision: applied.revision.get(),
            connector_id,
        })
    }

    async fn forget_sign_in(&self, caller: &Caller, connector: &ConnectorId) {
        let Some(sign_ins) = &self.sign_ins else {
            return;
        };
        let by = initiator(caller);
        for attempt in 1..=REMOVE_ATTEMPTS {
            let removed = sign_ins.remove(caller.organization(), connector, &by).await;
            let Err(error) = removed else {
                return;
            };
            if attempt == REMOVE_ATTEMPTS {
                tracing::warn!(
                    ?error,
                    "a removed connector's credential is left to the sweep"
                );
                return;
            }
            nessa_timer::clock::sleep(REMOVE_BACKOFF * attempt).await;
        }
    }
}

#[async_trait]
impl Handle<ConnectorsList> for TeamArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ConnectorsListParams,
    ) -> Result<ConnectorsListResult, Refused<ConnectorsListError>> {
        let owner = owner_filter(params.owner_id)?;
        let registry = self.registry()?;
        let asking = self.asking(caller).await?;
        let listed = registry.connectors(asking.who(), owner.as_ref()).await;
        let (revision, listed) = listed.map_err(ConnectorsListError::refused)?;
        let mut items = Vec::with_capacity(listed.len());
        for listed in listed {
            let status = self.status(caller, &listed.connector).await;
            items.push(connector(listed, status));
        }
        Ok(ConnectorsListResult {
            revision: revision.get(),
            items,
        })
    }
}

#[async_trait]
impl Handle<ConnectorsCreate> for TeamArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ConnectorsCreateParams,
    ) -> Result<ConnectorChangeResult, Refused<ConnectorsCreateError>> {
        let entropy = id_entropy(caller, "connector", &params.request_id);
        let id = ConnectorId::from_entropy(entropy);
        let owner = well_formed(GroupId::new(params.owner_id).ok())?;
        let name = well_formed(ConnectorName::new(params.name))?;
        let kind = match (params.kind, params.url.as_deref(), params.installation_id) {
            (WireKind::RemoteMcp, Some(url), None) => ConnectorKind::remote_mcp(url)
                .ok_or(Refused::Because(ConnectorsCreateError::ConnectorUrlInvalid))?,
            (WireKind::GithubApp, None, Some(installation)) => {
                self.installed(caller, &id, &owner, installation).await?
            }
            _ => return Err(Refused::Shared(SharedRefusal::InvalidRequest)),
        };
        let created = ConnectorChange::Create(TeamConnector {
            id,
            owner,
            kind,
            name,
        });
        self.change_connector(caller, params.request_id, params.if_revision, created)
            .await
    }
}

#[async_trait]
impl Handle<ConnectorsDelete> for TeamArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ConnectorRefParams,
    ) -> Result<ConnectorChangeResult, Refused<ConnectorsDeleteError>> {
        let id = well_formed(ConnectorId::new(params.connector_id))?;
        let change = ConnectorChange::Remove(id.clone());
        let removed = self.change_connector(caller, params.request_id, params.if_revision, change);
        let removed = removed.await?;
        self.forget_sign_in(caller, &id).await;
        Ok(removed)
    }
}

#[async_trait]
impl Handle<ConnectorsAuthorize> for TeamArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ConnectorRefParams,
    ) -> Result<ConnectorsAuthorizeResult, Refused<ConnectorsAuthorizeError>> {
        use ConnectorsAuthorizeError as Code;
        let id = well_formed(ConnectorId::new(params.connector_id))?;
        let sign_ins = self.sign_ins()?;
        let registry = self.registry()?;
        let ticket = sign_ins.ticket();
        let connector = {
            let _still_a_member = self.membership_held(caller).await?;
            let asking = self.asking(caller).await?;
            let revision = Revision::new(params.if_revision);
            let kept = registry.connector_to_manage(asking.who(), revision, &id);
            kept.await.map_err(Code::refused)?
        };
        let by = initiator(caller);
        let request = by_request(&by, &params.request_id);
        let organization = caller.organization();
        let answer = sign_ins.authorize(organization, &connector, &request, ticket, &by);
        let answer = answer.await.map_err(|refusal| {
            Refused::Unknown(match refusal {
                TeamAuthorizeRefusal::DiscoveryFailed => Code::ConnectorDiscoveryFailed,
                TeamAuthorizeRefusal::RegistrationUnsupported => {
                    Code::ConnectorRegistrationUnsupported
                }
                TeamAuthorizeRefusal::Capacity => Code::ConnectorLimitReached,
                TeamAuthorizeRefusal::Removed => Code::ConnectorNotFound,
                TeamAuthorizeRefusal::StoreUnavailable => {
                    return Refused::UnknownShared(SharedRefusal::Unavailable)
                }
            })
        })?;
        Ok(authorized(answer))
    }
}

#[async_trait]
impl Handle<ConnectorsRevoke> for TeamArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ConnectorRefParams,
    ) -> Result<ConnectorChangeResult, Refused<ConnectorsRevokeError>> {
        use ConnectorsRevokeError as Code;
        let id = well_formed(ConnectorId::new(&params.connector_id))?;
        let sign_ins = self.sign_ins()?;
        let registry = self.registry()?;
        let _still_a_member = self.membership_held(caller).await?;
        let asking = self.asking(caller).await?;
        let revision = Revision::new(params.if_revision);
        let kept = registry.connector_to_manage(asking.who(), revision, &id);
        kept.await.map_err(Code::refused)?;
        let by = initiator(caller);
        let request = by_request(&by, &params.request_id);
        let revoked = sign_ins.revoke_once(caller.organization(), &id, &by, &request);
        let revoked = revoked.await;
        let revoked = revoked.map_err(|_| Refused::UnknownShared(SharedRefusal::Unavailable))?;
        Ok(ConnectorChangeResult {
            request_id: params.request_id,
            applied: revoked == TeamRevoke::Removed,
            revision: params.if_revision,
            connector_id: params.connector_id,
        })
    }
}

fn by_request(initiator: &str, request: &str) -> String {
    format!("{initiator}\u{1f}{request}")
}
