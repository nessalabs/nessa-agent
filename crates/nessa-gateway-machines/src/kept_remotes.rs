use std::sync::Arc;

use async_trait::async_trait;
use nessa_contract_machines::methods::{
    RemoteAdd, RemoteAddError, RemoteCredential, RemoteCredentialError, RemoteList,
    RemoteListError, RemoteRemove, RemoteRemoveError,
};
use nessa_contract_machines::shapes::{
    RemoteAddParams, RemoteCredentialResult, RemoteGateway, RemoteIdParams, RemoteListResult,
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
            .on::<RemoteList, _>(&area)
            .on::<RemoteAdd, _>(&area)
            .on::<RemoteRemove, _>(&area)
            .on::<RemoteCredential, _>(&area)
    }
}

fn never<E>() -> Refused<E> {
    Refused::UnknownShared(SharedRefusal::Unavailable)
}

fn not_listed(failure: RemoteFailure) -> Refused<RemoteListError> {
    match failure {
        RemoteFailure::VaultLocked => Refused::Because(RemoteListError::VaultLocked),
        RemoteFailure::Unavailable => Refused::Shared(SharedRefusal::Unavailable),
        RemoteFailure::Refused(_) | RemoteFailure::NoFreePort | RemoteFailure::AuditUnavailable => {
            never()
        }
    }
}

fn not_read(failure: RemoteFailure) -> Refused<RemoteCredentialError> {
    match failure {
        RemoteFailure::VaultLocked => Refused::Because(RemoteCredentialError::VaultLocked),
        RemoteFailure::Refused(RemoteRefusal::NotFound) => {
            Refused::Because(RemoteCredentialError::RemoteNotFound)
        }
        RemoteFailure::Unavailable => Refused::Shared(SharedRefusal::Unavailable),
        RemoteFailure::Refused(
            RemoteRefusal::WrongGateway | RemoteRefusal::AlreadyAdded | RemoteRefusal::Full,
        )
        | RemoteFailure::NoFreePort
        | RemoteFailure::AuditUnavailable => never(),
    }
}

fn not_added(failure: RemoteFailure) -> Refused<RemoteAddError> {
    match failure {
        RemoteFailure::VaultLocked => Refused::Unknown(RemoteAddError::VaultLocked),
        RemoteFailure::Unavailable => Refused::UnknownShared(SharedRefusal::Unavailable),
        RemoteFailure::Refused(RemoteRefusal::WrongGateway) => {
            Refused::Because(RemoteAddError::WrongGateway)
        }
        RemoteFailure::Refused(RemoteRefusal::AlreadyAdded) => {
            Refused::Because(RemoteAddError::RemoteAlreadyAdded)
        }
        RemoteFailure::Refused(RemoteRefusal::Full) => {
            Refused::Because(RemoteAddError::RemoteLimit)
        }
        RemoteFailure::NoFreePort => Refused::Because(RemoteAddError::RemoteNoPort),
        RemoteFailure::AuditUnavailable => Refused::Because(RemoteAddError::AuditUnavailable),
        RemoteFailure::Refused(RemoteRefusal::NotFound) => never(),
    }
}

fn not_removed(failure: RemoteFailure) -> Refused<RemoteRemoveError> {
    match failure {
        RemoteFailure::VaultLocked => Refused::Unknown(RemoteRemoveError::VaultLocked),
        RemoteFailure::Unavailable => Refused::UnknownShared(SharedRefusal::Unavailable),
        RemoteFailure::Refused(RemoteRefusal::NotFound) => {
            Refused::Because(RemoteRemoveError::RemoteNotFound)
        }
        RemoteFailure::AuditUnavailable => Refused::Because(RemoteRemoveError::AuditUnavailable),
        RemoteFailure::Refused(
            RemoteRefusal::WrongGateway | RemoteRefusal::AlreadyAdded | RemoteRefusal::Full,
        )
        | RemoteFailure::NoFreePort => never(),
    }
}

#[async_trait]
impl Handle<RemoteList> for KeptRemotesArea {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<RemoteListResult, Refused<RemoteListError>> {
        let entries = self.remotes.list().map_err(not_listed)?;
        Ok(RemoteListResult {
            items: entries.into_iter().map(told).collect(),
        })
    }
}

#[async_trait]
impl Handle<RemoteAdd> for KeptRemotesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: RemoteAddParams,
    ) -> Result<RemoteGateway, Refused<RemoteAddError>> {
        let remote = new_remote(params).ok_or(Refused::Shared(SharedRefusal::InvalidRequest))?;
        let added = self.remotes.add(remote, named(caller));
        added.map(told).map_err(not_added)
    }
}

#[async_trait]
impl Handle<RemoteRemove> for KeptRemotesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: RemoteIdParams,
    ) -> Result<RemoteGateway, Refused<RemoteRemoveError>> {
        let removed = self.remotes.remove(&params.id, named(caller));
        removed.map(told).map_err(not_removed)
    }
}

#[async_trait]
impl Handle<RemoteCredential> for KeptRemotesArea {
    async fn handle(
        &self,
        _: &Caller,
        params: RemoteIdParams,
    ) -> Result<RemoteCredentialResult, Refused<RemoteCredentialError>> {
        let credential = self.remotes.credential(&params.id).map_err(not_read)?;
        Ok(RemoteCredentialResult {
            id: params.id,
            credential,
        })
    }
}

fn told(entry: Entry) -> RemoteGateway {
    RemoteGateway {
        id: entry.id,
        ssh_alias: entry.ssh_alias,
        gateway_id: entry.gateway_id,
        build_version: entry.build_version,
        local_port: u64::from(entry.local_port),
        added_at: entry.added_at,
    }
}

fn named(caller: &Caller) -> RemoteCaller {
    RemoteCaller {
        organization_id: caller.organization().as_str().to_owned(),
        principal_id: caller.principal().as_str().to_owned(),
        credential_id: caller.credential().as_str().to_owned(),
    }
}

fn new_remote(params: RemoteAddParams) -> Option<NewRemote> {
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
