use std::{path::Path, sync::Arc};

use nessa_account_key::{
    application::{AccountKeeper, AccountKeys, SignedIn, World},
    infrastructure::{
        cloud::CloudCalls, os::OsEntropy, sqlite::EncryptedStore, vault_codes::VaultCodes,
    },
};
use nessa_auth::application::ports::Clock;
use nessa_device_pairing::infrastructure::HostMachineName;
use nessa_gateway_cloud::nessa_cloud::{
    account_key::{
        application::KnownDevices,
        infrastructure::{CopiesAndPages, DurableAccountKeyAudit, KeyClock, ReadersOnceKnown},
    },
    application::{CloudAudit, HeldConnections},
    copies::infrastructure::CloudCopyLocks,
    directory::application::{AccountDevices, DeviceRemover},
};
use nessa_gateway_cloud::AccountKeyParts;
use nessa_vault::application::Vault;

use super::local_auth::conversation_root;

pub(super) struct Inputs<'a> {
    pub(super) namespace: &'a Path,
    pub(super) vault: Arc<Vault>,
    pub(super) connections: HeldConnections,
    pub(super) devices: Arc<dyn AccountDevices>,
    pub(super) cloud_audit: Arc<dyn CloudAudit>,
    pub(super) calls: CloudCalls,
    pub(super) clock: Arc<dyn Clock>,
    pub(super) copies: Arc<CloudCopyLocks>,
    pub(super) scheduler: &'a dyn nessa_deployment::application::Scheduler,
}

#[derive(Clone)]
pub(super) struct AccountKey {
    pub(super) parts: Arc<AccountKeyParts>,
    pub(super) keys: Arc<AccountKeys>,
    #[cfg(unix)]
    pub(super) readers: Arc<ReadersOnceKnown>,
    pub(super) things: Arc<CopiesAndPages>,
    pub(super) signed_in: Arc<SignedIn>,
    pub(super) calls: CloudCalls,
    #[cfg(unix)]
    pub(super) entropy: Arc<OsEntropy>,
}

pub(super) fn compose(inputs: Inputs<'_>) -> AccountKey {
    let Inputs {
        namespace,
        vault,
        connections,
        devices,
        cloud_audit,
        calls,
        clock,
        copies,
        scheduler,
    } = inputs;
    let signed_in = connections.signed_in.clone();
    let entropy = Arc::new(OsEntropy);
    let store = Arc::new(EncryptedStore::new(
        namespace.join("nessa-cloud").join("account-key.db"),
        vault.clone(),
        entropy.clone(),
    ));
    let codes = VaultCodes::new(vault);
    let audit = conversation_root(namespace)
        .join("audit")
        .join("account-key");
    let readers = Arc::new(ReadersOnceKnown::default());
    let things = Arc::new(CopiesAndPages::new(copies.clone()));
    let keys = Arc::new(AccountKeys::new(World {
        signed_in: signed_in.clone(),
        kept: store.clone(),
        people: store.clone(),
        keys_seen: store,
        codes: Arc::new(codes.clone()),
        services: Arc::new(calls.clone()),
        copies,
        things: things.clone(),
        readers: readers.clone(),
        audit: Arc::new(DurableAccountKeyAudit::new(audit, clock.clone())),
        clock: Arc::new(KeyClock(clock.clone())),
        entropy: entropy.clone(),
    }));
    let keeper = Arc::new(AccountKeeper::new(keys.clone(), signed_in.clone()));
    scheduler.spawn(
        "account_key",
        Box::pin(AccountKeeper::run(Arc::downgrade(&keeper))),
    );
    let machine = Arc::new(HostMachineName);
    AccountKey {
        parts: Arc::new(AccountKeyParts {
            keeper,
            codes,
            devices: Arc::new(KnownDevices::new(
                machine,
                devices.clone(),
                connections,
                clock.clone(),
            )),
            remover: Arc::new(DeviceRemover::new(devices, cloud_audit, clock)),
        }),
        keys,
        #[cfg(unix)]
        readers,
        things,
        signed_in,
        calls,
        #[cfg(unix)]
        entropy,
    }
}
