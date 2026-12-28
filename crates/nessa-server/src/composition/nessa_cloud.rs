use std::{path::Path, sync::Arc};

use nessa_account_key::{application::SignedIn, infrastructure::cloud::CloudCalls};
use nessa_auth::{
    application::ports::AccessReader, application::ports::PolicyEvaluator, domain::AudienceId,
    domain::Resource,
};
use nessa_cloud_client::{CloudClient, HttpTransport, ServiceAddress};
use nessa_device_pairing::infrastructure::HostMachineName;
use nessa_gateway_cloud::nessa_cloud::{
    application::{
        CloudConnectionWatcher, CloudSignIns, ConnectionParts, HeldConnections,
        NessaCloudConnections,
    },
    copies::{
        application::CopyKeeper,
        infrastructure::{CloudCopyLocks, StoredArtifacts},
    },
    directory::{
        application::{DirectoryInputs, NessaCloudDirectory},
        domain::NotListedReason,
        infrastructure::CloudDevices,
    },
    infrastructure::{
        phone_introductions, DurableNessaCloudAudit, LoopbackCloudCallbacks, NessaCloudConfig,
        NessaCloudVaultAccess, VaultDeviceIdentities, VaultSignIns,
    },
    publish::SignedInAccounts,
    usage::{infrastructure::CloudAccountRecord, CloudUsageReader, UsageService},
    webhooks::{
        application::{NessaCloudWebhooks, WebhookPorts},
        infrastructure::{
            EventBindingTurnAdmitter, SenderSignatures, SignedInInboxes, VaultCloudWebhooksStore,
        },
    },
};

use url::Url;

use super::local_auth::{conversation_root, SystemClock};

pub(super) struct NessaCloudComposition {
    pub(super) connections: Arc<NessaCloudConnections>,
    pub(super) directory: Arc<NessaCloudDirectory>,
    pub(super) usage: Arc<CloudUsageReader>,
    pub(super) accounts: Arc<SignedInAccounts>,
    pub(super) webhooks: Arc<NessaCloudWebhooks>,
    pub(super) admitter: Arc<EventBindingTurnAdmitter>,
    pub(super) pages_url: Url,
    pub(super) account_key: super::account_key::AccountKey,
    pub(super) copies: Option<Arc<CopyKeeper>>,
    pub(super) copied_artifacts: Arc<StoredArtifacts>,
}

pub(super) struct Inputs<'a> {
    pub(super) namespace: &'a Path,
    pub(super) vault: Arc<nessa_vault::application::Vault>,
    pub(super) audience: AudienceId,
    pub(super) gateway_resource: Resource,
    pub(super) access: Arc<dyn AccessReader>,
    pub(super) policy: Arc<dyn PolicyEvaluator>,
    pub(super) native: Option<&'a super::native_pairing::PreparedNative>,
    pub(super) copies_store: Option<nessa_data::SqlStore>,
    pub(super) scheduler: &'a dyn nessa_deployment::application::Scheduler,
}

pub(super) fn compose(inputs: Inputs<'_>) -> Option<NessaCloudComposition> {
    let Inputs {
        namespace,
        vault,
        audience,
        gateway_resource,
        access,
        policy,
        native,
        copies_store,
        scheduler,
    } = inputs;
    let config = match std::env::var_os("NESSA_CLOUD_APP") {
        None => NessaCloudConfig::released(),
        Some(path) => match std::fs::read(&path).map(|bytes| NessaCloudConfig::parse(&bytes)) {
            Ok(Ok(config)) => config,
            Ok(Err(problem)) => {
                tracing::error!(
                    ?problem,
                    "Nessa Cloud is off this run: NESSA_CLOUD_APP is invalid"
                );
                return None;
            }
            Err(error) => {
                tracing::error!(
                    %error,
                    "Nessa Cloud is off this run: NESSA_CLOUD_APP could not be read"
                );
                return None;
            }
        },
    };

    let clock = Arc::new(SystemClock);
    let vault_access = Arc::new(NessaCloudVaultAccess(vault.clone()));
    let audit = Arc::new(DurableNessaCloudAudit::new(
        conversation_root(namespace)
            .join("audit")
            .join("nessa-cloud"),
        clock.clone(),
    ));

    let Some(cloud) = client_of(&config) else {
        tracing::error!("Nessa Cloud is off this run: its client could not be built");
        return None;
    };
    let calls = CloudCalls::new(cloud.clone());
    let connections = Arc::new(NessaCloudConnections::new(ConnectionParts {
        access: vault_access.clone(),
        store: Arc::new(VaultSignIns(vault.clone())),
        identities: Arc::new(VaultDeviceIdentities::new(vault.clone())),
        cloud: cloud.clone(),
        sign_in_page: config.sign_in_page(),
        machine: Arc::new(HostMachineName),
        callbacks: Arc::new(LoopbackCloudCallbacks),
        audit: audit.clone(),
    }));
    scheduler.spawn(
        "cloud_connection",
        Box::pin(NessaCloudConnections::run(Arc::downgrade(&connections))),
    );

    let signed_in = Arc::new(SignedIn::new(Arc::new(CloudSignIns {
        access: vault_access.clone(),
        connections: connections.clone(),
    })));
    let watcher: Arc<dyn CloudConnectionWatcher> = signed_in.clone();
    connections.add_watcher(Arc::downgrade(&watcher));
    let held = HeldConnections { signed_in };
    let devices = Arc::new(CloudDevices {
        cloud,
        calls: calls.clone(),
    });

    let copied_artifacts = Arc::new(StoredArtifacts::default());
    let locks = Arc::new(CloudCopyLocks::default());
    let account_key = super::account_key::compose(super::account_key::Inputs {
        namespace,
        vault: vault.clone(),
        connections: held.clone(),
        devices: devices.clone(),
        cloud_audit: audit.clone(),
        calls: calls.clone(),
        clock: clock.clone(),
        copies: locks.clone(),
        scheduler,
    });
    let copies = copies_store.map(|store| {
        super::cloud_copies::compose(super::cloud_copies::Inputs {
            store,
            connections: &connections,
            account: &account_key,
            locks: &locks,
            artifacts: copied_artifacts.clone(),
            scheduler,
        })
    });

    let directory = Arc::new(NessaCloudDirectory::new(DirectoryInputs {
        connections: held.clone(),
        devices: devices.clone(),
        reach: match native {
            Some(native) => native.reached().ok_or(NotListedReason::NoRelay),
            None => Err(NotListedReason::LinkingOff),
        },
        machine: Arc::new(HostMachineName),
        audit: audit.clone(),
        clock: clock.clone(),
    }));
    let watcher: Arc<dyn CloudConnectionWatcher> = directory.clone();
    connections.add_watcher(Arc::downgrade(&watcher));
    scheduler.spawn(
        "cloud_directory",
        Box::pin(NessaCloudDirectory::run(Arc::downgrade(&directory))),
    );

    if let Some(native) = native {
        let gateway = native.introductions();
        gateway.bind_introductions(phone_introductions(
            gateway.clone(),
            &connections,
            held.signed_in.clone(),
            devices.clone(),
            audit.clone(),
        ));
    }

    let records: Arc<dyn UsageService> = Arc::new(CloudAccountRecord(calls.clone()));
    let accounts = Arc::new(SignedInAccounts::new(
        held.clone(),
        calls.clone(),
        records.clone(),
    ));
    let usage = Arc::new(CloudUsageReader::new(held.clone(), records));

    let admitter = Arc::new(EventBindingTurnAdmitter::new(
        audience,
        gateway_resource,
        access,
        policy,
        clock.clone(),
    ));

    let webhooks = NessaCloudWebhooks::new(WebhookPorts {
        access: vault_access,
        inboxes: Arc::new(SignedInInboxes {
            connections: held.clone(),
            calls: calls.clone(),
        }),
        store: Arc::new(VaultCloudWebhooksStore(vault)),
        signatures: Arc::new(SenderSignatures::new(Some(config.issuer_public_key))),
        admitter: admitter.clone(),
        audit,
        clock,
    });
    let watcher: Arc<dyn CloudConnectionWatcher> = webhooks.clone();
    connections.add_watcher(Arc::downgrade(&watcher));

    Some(NessaCloudComposition {
        connections,
        directory,
        usage,
        webhooks,
        admitter,
        accounts,
        pages_url: config.pages_url,
        account_key,
        copies,
        copied_artifacts,
    })
}

fn client_of(config: &NessaCloudConfig) -> Option<CloudClient> {
    let service = ServiceAddress::read(config.service_url.as_str()).ok()?;
    let user_agent = concat!("nessa-gateway/", env!("CARGO_PKG_VERSION"));
    let transport = HttpTransport::new(user_agent).ok()?;
    CloudClient::builder(service, transport).build().ok()
}
