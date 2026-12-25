use std::sync::Arc;

use async_trait::async_trait;
use nessa_contract_machines::methods::{
    RemoteGatewaysAdd, RemoteGatewaysAddError, RemoteGatewaysGetCredential,
    RemoteGatewaysGetCredentialError, RemoteGatewaysList, RemoteGatewaysListError,
    RemoteGatewaysRemove, RemoteGatewaysRemoveError,
};
use nessa_contract_machines::shapes::{
    RemoteGateway, RemoteGatewaysAddParams, RemoteGatewaysGetCredentialResult,
    RemoteGatewaysListResult, RemoteIdParams,
};
use nessa_gateway_frame::{Caller, Handle, Refused, Routes};
use nessa_host_core::client::GatewayId;
use nessa_product_values::{NoParams, SharedRefusal};
use nessa_ssh_forward::domain::SshAlias;

use crate::remote_gateways::application::{RemoteCaller, RemoteFailure, RemoteGateways};
use crate::remote_gateways::domain::{NewRemote, RemoteGateway as Entry, RemoteRefusal};

const MAX_BUILD_VERSION: usize = 128;
const MAX_CREDENTIAL: usize = 16384;

pub struct KeptRemotesArea {
    pub remotes: Arc<RemoteGateways>,
}

impl KeptRemotesArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<RemoteGatewaysList, _>(&area)
            .on::<RemoteGatewaysAdd, _>(&area)
            .on::<RemoteGatewaysRemove, _>(&area)
            .on::<RemoteGatewaysGetCredential, _>(&area)
    }
}

fn never<E>() -> Refused<E> {
    Refused::UnknownShared(SharedRefusal::Unavailable)
}

fn not_listed(failure: RemoteFailure) -> Refused<RemoteGatewaysListError> {
    match failure {
        RemoteFailure::VaultLocked => Refused::Because(RemoteGatewaysListError::VaultLocked),
        RemoteFailure::Unavailable => Refused::Shared(SharedRefusal::Unavailable),
        RemoteFailure::Refused(_) | RemoteFailure::NoFreePort | RemoteFailure::AuditUnavailable => {
            never()
        }
    }
}

fn not_read(failure: RemoteFailure) -> Refused<RemoteGatewaysGetCredentialError> {
    match failure {
        RemoteFailure::VaultLocked => {
            Refused::Because(RemoteGatewaysGetCredentialError::VaultLocked)
        }
        RemoteFailure::Refused(RemoteRefusal::NotFound) => {
            Refused::Because(RemoteGatewaysGetCredentialError::RemoteNotFound)
        }
        RemoteFailure::Unavailable => Refused::Shared(SharedRefusal::Unavailable),
        RemoteFailure::Refused(
            RemoteRefusal::WrongGateway | RemoteRefusal::AlreadyAdded | RemoteRefusal::Full,
        )
        | RemoteFailure::NoFreePort
        | RemoteFailure::AuditUnavailable => never(),
    }
}

fn not_added(failure: RemoteFailure) -> Refused<RemoteGatewaysAddError> {
    match failure {
        RemoteFailure::VaultLocked => Refused::Unknown(RemoteGatewaysAddError::VaultLocked),
        RemoteFailure::Unavailable => Refused::UnknownShared(SharedRefusal::Unavailable),
        RemoteFailure::Refused(RemoteRefusal::WrongGateway) => {
            Refused::Because(RemoteGatewaysAddError::WrongGateway)
        }
        RemoteFailure::Refused(RemoteRefusal::AlreadyAdded) => {
            Refused::Because(RemoteGatewaysAddError::RemoteExists)
        }
        RemoteFailure::Refused(RemoteRefusal::Full) => {
            Refused::Because(RemoteGatewaysAddError::RemoteLimitReached)
        }
        RemoteFailure::NoFreePort => Refused::Because(RemoteGatewaysAddError::RemoteNoPort),
        RemoteFailure::AuditUnavailable => {
            Refused::Because(RemoteGatewaysAddError::AuditUnavailable)
        }
        RemoteFailure::Refused(RemoteRefusal::NotFound) => never(),
    }
}

fn not_removed(failure: RemoteFailure) -> Refused<RemoteGatewaysRemoveError> {
    match failure {
        RemoteFailure::VaultLocked => Refused::Unknown(RemoteGatewaysRemoveError::VaultLocked),
        RemoteFailure::Unavailable => Refused::UnknownShared(SharedRefusal::Unavailable),
        RemoteFailure::Refused(RemoteRefusal::NotFound) => {
            Refused::Because(RemoteGatewaysRemoveError::RemoteNotFound)
        }
        RemoteFailure::AuditUnavailable => {
            Refused::Because(RemoteGatewaysRemoveError::AuditUnavailable)
        }
        RemoteFailure::Refused(
            RemoteRefusal::WrongGateway | RemoteRefusal::AlreadyAdded | RemoteRefusal::Full,
        )
        | RemoteFailure::NoFreePort => never(),
    }
}

#[async_trait]
impl Handle<RemoteGatewaysList> for KeptRemotesArea {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<RemoteGatewaysListResult, Refused<RemoteGatewaysListError>> {
        let entries = self.remotes.list().map_err(not_listed)?;
        Ok(RemoteGatewaysListResult {
            items: entries.into_iter().map(told).collect(),
        })
    }
}

#[async_trait]
impl Handle<RemoteGatewaysAdd> for KeptRemotesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: RemoteGatewaysAddParams,
    ) -> Result<RemoteGateway, Refused<RemoteGatewaysAddError>> {
        let remote = new_remote(params).ok_or(Refused::Shared(SharedRefusal::InvalidRequest))?;
        let added = self.remotes.add(remote, named(caller));
        added.map(told).map_err(not_added)
    }
}

#[async_trait]
impl Handle<RemoteGatewaysRemove> for KeptRemotesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: RemoteIdParams,
    ) -> Result<RemoteGateway, Refused<RemoteGatewaysRemoveError>> {
        let removed = self
            .remotes
            .remove(&params.remote_gateway_id, named(caller));
        removed.map(told).map_err(not_removed)
    }
}

#[async_trait]
impl Handle<RemoteGatewaysGetCredential> for KeptRemotesArea {
    async fn handle(
        &self,
        _: &Caller,
        params: RemoteIdParams,
    ) -> Result<RemoteGatewaysGetCredentialResult, Refused<RemoteGatewaysGetCredentialError>> {
        let credential = self
            .remotes
            .credential(&params.remote_gateway_id)
            .map_err(not_read)?;
        Ok(RemoteGatewaysGetCredentialResult {
            remote_gateway_id: params.remote_gateway_id,
            credential,
        })
    }
}

fn told(entry: Entry) -> RemoteGateway {
    RemoteGateway {
        remote_gateway_id: entry.id,
        ssh_alias: entry.ssh_alias,
        gateway_id: entry.gateway_id,
        build_version: entry.build_version,
        local_port: u64::from(entry.local_port),
        added_at_seconds: entry.added_at,
    }
}

fn named(caller: &Caller) -> RemoteCaller {
    RemoteCaller {
        organization_id: caller.organization().as_str().to_owned(),
        principal_id: caller.principal().as_str().to_owned(),
        credential_id: caller.credential().as_str().to_owned(),
    }
}

fn new_remote(params: RemoteGatewaysAddParams) -> Option<NewRemote> {
    let plain = |text: &str, most: usize| {
        (1..=most).contains(&text.len()) && !text.chars().any(char::is_control)
    };
    let fits = SshAlias::parse(&params.ssh_alias).is_ok()
        && GatewayId::parse(&params.gateway_id).is_some()
        && plain(&params.build_version, MAX_BUILD_VERSION)
        && plain(&params.credential, MAX_CREDENTIAL);
    fits.then_some(NewRemote {
        ssh_alias: params.ssh_alias,
        gateway_id: params.gateway_id,
        build_version: params.build_version,
        credential: params.credential,
    })
}
