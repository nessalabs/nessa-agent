use std::{path::Path, sync::Arc};

use nessa_account_key::{
    application::{AccountKeeper, AccountKeys, LockedCopies, SignedIn, World},
    infrastructure::{
        http::{HttpKeyServices, SignedInAccess},
        os::OsEntropy,
        sqlite::EncryptedStore,
        vault_codes::VaultCodes,
    },
};
use nessa_auth::application::ports::Clock;
use nessa_device_pairing::infrastructure::HostMachineName;
use nessa_gateway::nessa_cloud::{
    account_key::{
        application::{KnownDevices, ThisDevice},
        infrastructure::{
            CloudSignIns, DurableAccountKeyAudit, KeyClock, ReadersOnceKnown, SignedDeviceNames,
        },
    },
    application::{CloudConnectionWatcher, NessaCloudConnections},
    directory::{application::NessaCloudDirectory, infrastructure::SignedDevicesHttpClient},
    infrastructure::{NessaCloudConfig, NessaCloudVaultAccess},
};
use nessa_gateway::product::AccountKeyRoutes;
use nessa_vault::application::Vault;

use super::local_auth::conversation_root;

pub(super) struct Inputs<'a> {
    pub(super) namespace: &'a Path,
    pub(super) vault: Arc<Vault>,
    pub(super) connections: Arc<NessaCloudConnections>,
    pub(super) devices: Arc<SignedDevicesHttpClient>,
    pub(super) config: &'a NessaCloudConfig,
    pub(super) clock: Arc<dyn Clock>,
    pub(super) copies: Arc<dyn LockedCopies>,
}

pub(super) struct AccountKey {
    pub(super) routes: Arc<AccountKeyRoutes>,
    pub(super) keys: Arc<AccountKeys>,
    pub(super) readers: Arc<ReadersOnceKnown>,
    pub(super) signed_in: Arc<SignedIn>,
    pub(super) access: Arc<SignedInAccess>,
    pub(super) entropy: Arc<OsEntropy>,
}

pub(super) fn compose(inputs: Inputs<'_>) -> Option<AccountKey> {
    let Inputs {
        namespace,
        vault,
        connections,
        devices,
        config,
        clock,
        copies,
    } = inputs;
    let signed_in = Arc::new(SignedIn::new(Arc::new(CloudSignIns {
        access: Arc::new(NessaCloudVaultAccess(vault.clone())),
        connections: connections.clone(),
    })));
    let watcher: Arc<dyn CloudConnectionWatcher> = signed_in.clone();
    connections.add_watcher(Arc::downgrade(&watcher));
    let access = Arc::new(SignedInAccess {
        base: config.pages_url.clone(),
        signed_in: signed_in.clone(),
    });
    let services = match HttpKeyServices::new(config.pages_url.clone()) {
        Ok(services) => Arc::new(services),
        Err(problem) => {
            tracing::error!(
                ?problem,
                "the account key is off this run: its HTTP client could not be built"
            );
            return None;
        }
    };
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
    let keys = Arc::new(AccountKeys::new(World {
        signed_in: signed_in.clone(),
        kept: store.clone(),
        people: store.clone(),
        keys_seen: store,
        codes: Arc::new(codes.clone()),
        services,
        copies,
        readers: readers.clone(),
        audit: Arc::new(DurableAccountKeyAudit::new(audit, clock.clone())),
        clock: Arc::new(KeyClock(clock.clone())),
        entropy: entropy.clone(),
    }));
    let keeper = Arc::new(AccountKeeper::new(keys.clone(), signed_in.clone()));
    tokio::spawn(AccountKeeper::run(Arc::downgrade(&keeper)));
    let names = SignedDeviceNames {
        client: devices,
        devices_url: config.devices_origin(),
    };
    let this = ThisDevice {
        machine: Arc::new(HostMachineName),
        platform: NessaCloudDirectory::platform(),
    };
    Some(AccountKey {
        routes: Arc::new(AccountKeyRoutes {
            keeper,
            codes,
            devices: Arc::new(KnownDevices::new(this, Arc::new(names), connections, clock)),
        }),
        keys,
        readers,
        signed_in,
        access,
        entropy,
    })
}
