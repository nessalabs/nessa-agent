//! One audited credential-registry open path for serving and offline auth.

use super::local_auth::SystemClock;
use crate::core::RunError;
use nessa_auth::{
    adapters::local::{
        DurableCredentialRegistryRefusalAudit, LocalCredentialStore, LocalStoreConfig,
    },
    application::{
        credential_registry::{
            CredentialRegistryRefusal, CredentialRegistryRefusalAudit,
            CredentialRegistryRefusalCause, CredentialRegistryRefusalInitiator,
        },
        ports::GrantPolicyEvaluator,
    },
};
use nessa_deployment::{
    application::{RegistryScope, RegistryStore},
    Epoch,
};
use std::{path::Path, sync::Arc};

/// Where the credential registry is kept: a file under the auth directory on
/// one machine, or a shared deployment's registry store, written at the
/// leader's epoch (ADR 1705).
#[derive(Clone)]
pub(super) enum RegistrySource {
    File,
    Shared {
        store: Arc<dyn RegistryStore>,
        epoch: Epoch,
    },
}

impl RegistrySource {
    /// Whether a registry was set up already, without opening it for writes.
    pub(super) fn initialized(&self, directory: &Path) -> Result<bool, RunError> {
        match self {
            Self::File => Ok(directory.join(FILE).exists()),
            Self::Shared { store, .. } => store
                .load(&RegistryScope::new(
                    nessa_auth::adapters::local::CREDENTIAL_REGISTRY_SCOPE,
                ))
                .map(|document| document.is_some())
                .map_err(|error| RunError::Authentication(error.to_string())),
        }
    }
}

const FILE: &str = "credentials.v1.json";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RegistryOpenContext {
    GatewayStartup,
    AutomaticProvisioning,
    LocalAuthCommand,
}

pub(super) fn open(
    directory: &Path,
    config: LocalStoreConfig,
    grants: Arc<dyn GrantPolicyEvaluator>,
    context: RegistryOpenContext,
    source: &RegistrySource,
) -> Result<LocalCredentialStore, RunError> {
    let opened = match source {
        RegistrySource::File => {
            LocalCredentialStore::open_with_config(directory, FILE, config, grants)
        }
        RegistrySource::Shared { store, epoch } => {
            LocalCredentialStore::open_shared(directory, store.clone(), *epoch, config, grants)
        }
    };
    match opened {
        Ok(store) => Ok(store),
        Err(error) => {
            let audit_failure = error.invalid_registry().and_then(|(target, fault)| {
                let (cause, initiator) = match context {
                    RegistryOpenContext::GatewayStartup => (
                        CredentialRegistryRefusalCause::GatewayStartup,
                        CredentialRegistryRefusalInitiator::Automatic,
                    ),
                    RegistryOpenContext::AutomaticProvisioning => (
                        CredentialRegistryRefusalCause::AutomaticProvisioning,
                        CredentialRegistryRefusalInitiator::Automatic,
                    ),
                    RegistryOpenContext::LocalAuthCommand => (
                        CredentialRegistryRefusalCause::LocalAuthCommand,
                        CredentialRegistryRefusalInitiator::LocalProcess,
                    ),
                };
                let refusal = CredentialRegistryRefusal::new(
                    target.to_path_buf(),
                    fault.clone(),
                    cause,
                    initiator,
                );
                DurableCredentialRegistryRefusalAudit::new(
                    directory.to_path_buf(),
                    "audit/credential-registry-refusals".into(),
                    Arc::new(SystemClock),
                )
                .record(&refusal)
                .err()
            });
            Err(RunError::registry(error, audit_failure))
        }
    }
}
