use std::sync::Arc;

use async_trait::async_trait;
use nessa_contract_machines::{
    events::REMOTE_GATEWAYS_LIST_CHANGED,
    methods::{
        RemoteGatewaysAdd, RemoteGatewaysAddError, RemoteGatewaysGetCredential,
        RemoteGatewaysGetCredentialError, RemoteGatewaysList, RemoteGatewaysListError,
        RemoteGatewaysRemove, RemoteGatewaysRemoveError,
    },
    shapes::{
        RemoteGateway, RemoteGatewaysAddParams, RemoteGatewaysGetCredentialResult,
        RemoteGatewaysListResult, RemoteIdParams,
    },
};
use nessa_gateway_frame::{
    Caller, ChangeWatchers, Handle, OnConnection, Opened, Refused, Routes, UntilItEnds,
};
use nessa_host_core::client::GatewayId;
use nessa_product_values::{NoParams, SharedRefusal};
use nessa_ssh_forward::domain::SshAlias;

use crate::remote_gateways::application::{RemoteCaller, RemoteFailure, RemoteGateways};
use crate::remote_gateways::domain::{NewRemote, RemoteGateway as Entry, RemoteRefusal};

const MAX_BUILD_VERSION: usize = 128;
const MAX_CREDENTIAL: usize = 16384;

pub struct KeptRemotesArea {
    remotes: Arc<RemoteGateways>,
    watchers: ChangeWatchers,
}

impl KeptRemotesArea {
    pub fn new(remotes: Arc<RemoteGateways>) -> Arc<Self> {
        Arc::new(Self {
            remotes,
            watchers: ChangeWatchers::new(REMOTE_GATEWAYS_LIST_CHANGED),
        })
    }

    pub fn routes(self: &Arc<Self>) -> Routes {
        Routes::new()
            .on::<RemoteGatewaysList, _>(self)
            .on::<RemoteGatewaysAdd, _>(self)
            .on::<RemoteGatewaysRemove, _>(self)
            .on::<RemoteGatewaysGetCredential, _>(self)
    }
}

impl OnConnection for KeptRemotesArea {
    fn opened(&self, connection: Opened) -> UntilItEnds {
        self.watchers.opened(connection)
    }
}

fn never<E>() -> Refused<E> {
    Refused::UnknownShared(SharedRefusal::Unavailable)
}

fn not_listed(failure: RemoteFailure) -> Refused<RemoteGatewaysListError> {
    match failure {
        RemoteFailure::VaultLocked => Refused::Because(RemoteGatewaysListError::VaultLocked),
        RemoteFailure::Unavailable => Refused::Shared(SharedRefusal::Unavailable),
        _ => never(),
    }
}

fn not_read(failure: RemoteFailure) -> Refused<RemoteGatewaysGetCredentialError> {
    use RemoteGatewaysGetCredentialError as E;
    match failure {
        RemoteFailure::VaultLocked => Refused::Because(E::VaultLocked),
        RemoteFailure::Refused(RemoteRefusal::NotFound) => Refused::Because(E::RemoteNotFound),
        RemoteFailure::Unavailable => Refused::Shared(SharedRefusal::Unavailable),
        _ => never(),
    }
}

fn not_added(failure: RemoteFailure) -> Refused<RemoteGatewaysAddError> {
    use RemoteFailure as F;
    use RemoteGatewaysAddError as E;
    use RemoteRefusal as R;
    match failure {
        F::VaultLocked => Refused::Unknown(E::VaultLocked),
        F::Unavailable => Refused::UnknownShared(SharedRefusal::Unavailable),
        F::Refused(R::WrongGateway) => Refused::Because(E::WrongGateway),
        F::Refused(R::AlreadyAdded) => Refused::Because(E::RemoteExists),
        F::Refused(R::Full) => Refused::Because(E::RemoteLimitReached),
        F::NoFreePort => Refused::Because(E::RemoteNoPort),
        F::AuditUnavailable => Refused::Because(E::AuditUnavailable),
        F::Refused(R::NotFound) => never(),
    }
}

fn not_removed(failure: RemoteFailure) -> Refused<RemoteGatewaysRemoveError> {
    use RemoteFailure as F;
    use RemoteGatewaysRemoveError as E;
    match failure {
        F::VaultLocked => Refused::Unknown(E::VaultLocked),
        F::Unavailable => Refused::UnknownShared(SharedRefusal::Unavailable),
        F::Refused(RemoteRefusal::NotFound) => Refused::Because(E::RemoteNotFound),
        F::AuditUnavailable => Refused::Because(E::AuditUnavailable),
        _ => never(),
    }
}

#[async_trait]
impl Handle<RemoteGatewaysList> for KeptRemotesArea {
    async fn handle(
        &self,
        caller: &Caller,
        _: NoParams,
    ) -> Result<RemoteGatewaysListResult, Refused<RemoteGatewaysListError>> {
        self.watchers.watch(caller.connection());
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
        let added = self.remotes.add(remote, named(caller)).map_err(not_added)?;
        self.watchers.notify();
        Ok(told(added))
    }
}

#[async_trait]
impl Handle<RemoteGatewaysRemove> for KeptRemotesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: RemoteIdParams,
    ) -> Result<RemoteGateway, Refused<RemoteGatewaysRemoveError>> {
        let id = &params.remote_gateway_id;
        let removed = self.remotes.remove(id, named(caller));
        let removed = removed.map_err(not_removed)?;
        self.watchers.notify();
        Ok(told(removed))
    }
}

#[async_trait]
impl Handle<RemoteGatewaysGetCredential> for KeptRemotesArea {
    async fn handle(
        &self,
        _: &Caller,
        params: RemoteIdParams,
    ) -> Result<RemoteGatewaysGetCredentialResult, Refused<RemoteGatewaysGetCredentialError>> {
        let id = params.remote_gateway_id;
        let credential = self.remotes.credential(&id).map_err(not_read)?;
        Ok(RemoteGatewaysGetCredentialResult {
            remote_gateway_id: id,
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
