//! Nessa Cloud account sign-in, composed once per run.
use std::{path::Path, sync::Arc};

use super::local_auth::{conversation_root, SystemClock};
use nessa_gateway::nessa_cloud::{
    application::NessaCloudConnections,
    infrastructure::{
        CloudGatewayIdentity, ConfiguredCloudEndpoint, DurableNessaCloudAudit,
        Ed25519CloudTokenVerifier, LoopbackCloudCallbacks, NessaCloudConfig, NessaCloudVaultAccess,
        VaultCloudConnectionStore,
    },
};

pub(super) struct NessaCloudComposition {
    pub(super) connections: Arc<NessaCloudConnections>,
    #[allow(dead_code)]
    pub(super) identity: Arc<CloudGatewayIdentity>,
}

pub(super) fn compose(
    namespace: &Path,
    vault: Arc<nessa_vault::application::Vault>,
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

    let connections = Arc::new(NessaCloudConnections::new(
        Arc::new(NessaCloudVaultAccess(vault.clone())),
        Arc::new(VaultCloudConnectionStore(vault)),
        Arc::new(ConfiguredCloudEndpoint::new(
            config.clone(),
            identity.public_key(),
        )),
        Arc::new(Ed25519CloudTokenVerifier::from_config(&config)),
        Arc::new(LoopbackCloudCallbacks),
        Arc::new(DurableNessaCloudAudit::new(
            conversation_root(namespace)
                .join("audit")
                .join("nessa-cloud"),
            Arc::new(SystemClock),
        )),
        Arc::new(SystemClock),
    ));

    Some(NessaCloudComposition {
        connections,
        identity,
    })
}
