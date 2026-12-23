//! Nessa Cloud account sign-in and encrypted incoming webhooks, composed once per run.
use std::{path::Path, sync::Arc};

use nessa_account_key::application::SignedIn;
use nessa_auth::{
    application::ports::{AccessReader, PolicyEvaluator},
    domain::{AudienceId, Resource},
};
use nessa_device_pairing::{
    application::MachineName, infrastructure::HostMachineName, infrastructure::IntroductionWiring,
};
use nessa_gateway::nessa_cloud::{
    account_key::infrastructure::CloudSignIns,
    application::{CloudConnectionWatcher, CloudDeparture, HeldConnections, NessaCloudConnections},
    copies::{
        application::CopyKeeper,
        infrastructure::{CloudCopyLocks, StoredArtifacts},
    },
    directory::{
        application::{DirectoryInputs, NessaCloudDirectory},
        infrastructure::{SignedDevicesHttpClient, VaultDirectoryStore},
    },
    infrastructure::{
        CloudGatewayIdentity, CloudIntroductionAudit, CloudIntroductionVerifier,
        ConfiguredCloudEndpoint, DurableNessaCloudAudit, Ed25519CloudTokenVerifier,
        LoopbackCloudCallbacks, NessaCloudConfig, NessaCloudVaultAccess, VaultCloudConnectionStore,
    },
    usage::{
        infrastructure::{ConnectedUsageAccounts, HttpUsageService},
        CloudUsageReader,
    },
    webhooks::{
        application::NessaCloudWebhooks,
        infrastructure::{
            BinaryWsStreamConnector, EventBindingTurnAdmitter, HpkeHooksCrypto,
            SignedHooksHttpClient, VaultCloudWebhooksStore,
        },
    },
};

use url::Url;

use super::local_auth::{conversation_root, SystemClock};

pub(super) struct NessaCloudComposition {
    pub(super) connections: Arc<NessaCloudConnections>,
    pub(super) directory: Option<Arc<NessaCloudDirectory>>,
    pub(super) usage: Option<Arc<CloudUsageReader>>,
    pub(super) webhooks: Arc<NessaCloudWebhooks>,
    pub(super) admitter: Arc<EventBindingTurnAdmitter>,
    pub(super) pages_url: Url,
    signed_in: Arc<SignedIn>,
    connection_store: Arc<VaultCloudConnectionStore>,
    pub(super) account_key: Option<super::account_key::AccountKey>,
    pub(super) copies: Option<Arc<CopyKeeper>>,
    pub(super) copied_artifacts: Arc<StoredArtifacts>,
}

impl NessaCloudComposition {
    pub(super) fn held_connections(&self) -> HeldConnections {
        HeldConnections {
            signed_in: self.signed_in.clone(),
            store: self.connection_store.clone(),
        }
    }
}

pub(super) struct Inputs<'a> {
    pub(super) namespace: &'a Path,
    pub(super) vault: Arc<nessa_vault::application::Vault>,
    pub(super) audience: AudienceId,
    pub(super) gateway_resource: Resource,
    pub(super) access: Arc<dyn AccessReader>,
    pub(super) policy: Arc<dyn PolicyEvaluator>,
    pub(super) native: Option<&'a super::native_pairing::PreparedNative>,
    pub(super) copies_store: Option<nessa_sql::SqlStore>,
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

    let identity = match CloudGatewayIdentity::load_or_create(&namespace.join("nessa-cloud")) {
        Ok(identity) => Arc::new(identity),
        Err(problem) => {
            tracing::error!(
                ?problem,
                "Nessa Cloud is off this run: gateway identity key could not be opened"
            );
            return None;
        }
    };

    let clock = Arc::new(SystemClock);
    let control = match SignedHooksHttpClient::new(identity.clone(), clock.clone()) {
        Ok(client) => Arc::new(client),
        Err(_) => {
            tracing::error!("Nessa Cloud is off this run: hooks HTTP client could not be built");
            return None;
        }
    };

    let vault_access = Arc::new(NessaCloudVaultAccess(vault.clone()));
    let audit = Arc::new(DurableNessaCloudAudit::new(
        conversation_root(namespace)
            .join("audit")
            .join("nessa-cloud"),
        clock.clone(),
    ));

    let connection_store = Arc::new(VaultCloudConnectionStore(vault.clone()));
    let connections = Arc::new(NessaCloudConnections::new(
        vault_access.clone(),
        connection_store.clone(),
        Arc::new(ConfiguredCloudEndpoint::new(
            config.clone(),
            identity.public_key(),
        )),
        Arc::new(Ed25519CloudTokenVerifier::from_config(&config)),
        Arc::new(LoopbackCloudCallbacks),
        audit.clone(),
        clock.clone(),
    ));

    let signed_in = Arc::new(SignedIn::new(Arc::new(CloudSignIns {
        access: vault_access.clone(),
        connections: connections.clone(),
    })));
    let watcher: Arc<dyn CloudConnectionWatcher> = signed_in.clone();
    connections.add_watcher(Arc::downgrade(&watcher));

    let mut account_key = None;
    let mut copies = None;
    let copied_artifacts = Arc::new(StoredArtifacts::default());
    let directory = match SignedDevicesHttpClient::new(identity.clone(), clock.clone()) {
        Ok(client) => {
            let client = Arc::new(client);
            let locks = Arc::new(CloudCopyLocks::default());
            let account = super::account_key::compose(super::account_key::Inputs {
                namespace,
                vault: vault.clone(),
                connections: connections.clone(),
                devices: client.clone(),
                config: &config,
                clock: clock.clone(),
                copies: locks.clone(),
                signed_in: signed_in.clone(),
            });
            copies = account.as_ref().and_then(|account| {
                super::cloud_copies::compose(super::cloud_copies::Inputs {
                    store: copies_store?,
                    connections: &connections,
                    account,
                    locks: &locks,
                    artifacts: copied_artifacts.clone(),
                    config: &config,
                })
            });
            account_key = account;
            let directory = Arc::new(NessaCloudDirectory::new(DirectoryInputs {
                connections: connections.clone(),
                store: Arc::new(VaultDirectoryStore(vault.clone())),
                client,
                signer: native.map(super::native_pairing::PreparedNative::record_signer),
                linking: native.is_some(),
                relay: native
                    .and_then(super::native_pairing::PreparedNative::relay)
                    .map(String::from),
                machine: Arc::new(HostMachineName) as Arc<dyn MachineName>,
                platform: NessaCloudDirectory::platform(),
                devices_url: config.devices_origin(),
                audit: audit.clone(),
                clock: clock.clone(),
            }));
            let departure: Arc<dyn CloudDeparture> = directory.clone();
            connections.add_departure(Arc::downgrade(&departure));
            let watcher: Arc<dyn CloudConnectionWatcher> = directory.clone();
            connections.add_watcher(Arc::downgrade(&watcher));
            tokio::spawn(NessaCloudDirectory::run(Arc::downgrade(&directory)));
            Some(directory)
        }
        Err(_) => {
            tracing::error!(
                "the Nessa Cloud directory is off this run: its HTTP client could not be built"
            );
            None
        }
    };
    if let Some(native) = native {
        native.bind_introductions(IntroductionWiring {
            verifier: Arc::new(CloudIntroductionVerifier::new(
                config.issuer_public_key,
                connections.clone(),
            )),
            audit: Arc::new(CloudIntroductionAudit::new(audit.clone())),
        });
    }

    let usage = match HttpUsageService::new(&config.web_url) {
        Ok(service) => Some(Arc::new(CloudUsageReader::new(
            Arc::new(ConnectedUsageAccounts(connections.clone())),
            Arc::new(service),
        ))),
        Err(_) => {
            tracing::error!(
                "Nessa Cloud usage is off this run: its HTTP client could not be built"
            );
            None
        }
    };

    let admitter = Arc::new(EventBindingTurnAdmitter::new(
        audience,
        gateway_resource,
        access,
        policy,
        clock.clone(),
    ));

    let webhooks = NessaCloudWebhooks::new(
        vault_access,
        connections.clone(),
        Arc::new(VaultCloudWebhooksStore(vault)),
        Arc::new(HpkeHooksCrypto::new(config.issuer_public_key)),
        control,
        Arc::new(BinaryWsStreamConnector::new(identity)),
        admitter.clone(),
        audit,
        clock,
    );

    Some(NessaCloudComposition {
        connections,
        directory,
        usage,
        webhooks,
        admitter,
        pages_url: config.pages_url,
        signed_in,
        connection_store,
        account_key,
        copies,
        copied_artifacts,
    })
}
