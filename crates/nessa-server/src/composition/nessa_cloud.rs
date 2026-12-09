//! Nessa Cloud account sign-in and encrypted incoming webhooks, composed once per run.
use std::{path::Path, sync::Arc};

use nessa_auth::{
    application::ports::{AccessReader, PolicyEvaluator},
    domain::{AudienceId, Resource},
};
use nessa_gateway::nessa_cloud::{
    application::NessaCloudConnections,
    infrastructure::{
        CloudGatewayIdentity, ConfiguredCloudEndpoint, DurableNessaCloudAudit,
        Ed25519CloudTokenVerifier, LoopbackCloudCallbacks, NessaCloudConfig, NessaCloudVaultAccess,
        VaultCloudConnectionStore,
    },
    webhooks::{
        application::NessaCloudWebhooks,
        infrastructure::{
            BinaryWsStreamConnector, EventBindingTurnAdmitter, HpkeHooksCrypto,
            SignedHooksHttpClient, VaultCloudWebhooksStore,
        },
    },
};

use super::local_auth::{conversation_root, SystemClock};

pub(super) struct NessaCloudComposition {
    pub(super) connections: Arc<NessaCloudConnections>,
    pub(super) webhooks: Arc<NessaCloudWebhooks>,
    pub(super) admitter: Arc<EventBindingTurnAdmitter>,
}

pub(super) fn compose(
    namespace: &Path,
    vault: Arc<nessa_vault::application::Vault>,
    audience: AudienceId,
    gateway_resource: Resource,
    access: Arc<dyn AccessReader>,
    policy: Arc<dyn PolicyEvaluator>,
) -> Option<NessaCloudComposition> {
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

    let connections = Arc::new(NessaCloudConnections::new(
        vault_access.clone(),
        Arc::new(VaultCloudConnectionStore(vault.clone())),
        Arc::new(ConfiguredCloudEndpoint::new(
            config.clone(),
            identity.public_key(),
        )),
        Arc::new(Ed25519CloudTokenVerifier::from_config(&config)),
        Arc::new(LoopbackCloudCallbacks),
        audit.clone(),
        clock.clone(),
    ));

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
        Arc::new(HpkeHooksCrypto),
        control,
        Arc::new(BinaryWsStreamConnector::new(identity)),
        admitter.clone(),
        audit,
        clock,
    );

    Some(NessaCloudComposition {
        connections,
        webhooks,
        admitter,
    })
}
