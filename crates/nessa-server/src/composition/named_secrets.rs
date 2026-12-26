use std::{path::Path, sync::Arc};

use nessa_gateway_machines::named_secrets::{
    application::NamedSecrets,
    infrastructure::{CedarSecretPolicy, DurableSecretAudit, StoredRing},
};
use nessa_vault::{
    application::{Vault, VaultSecret},
    domain::EntryName,
};

use super::local_auth::{conversation_root, SystemClock};
use crate::core::RunError;

const ENTRY: &str = "named-secrets";

pub(super) fn compose(namespace: &Path, vault: &Arc<Vault>) -> Result<Arc<NamedSecrets>, RunError> {
    let entry = EntryName::new(ENTRY.to_owned()).expect("the name fits a vault entry");
    let policy = CedarSecretPolicy::new()
        .map_err(|_| RunError::Agent("the policy for named keys did not load".into()))?;
    Ok(Arc::new(NamedSecrets::new(
        Arc::new(StoredRing::new(Arc::new(VaultSecret::new(
            vault.clone(),
            entry,
        )))),
        Arc::new(policy),
        Arc::new(DurableSecretAudit::new(
            conversation_root(namespace)
                .join("audit")
                .join("named-secrets"),
            Arc::new(SystemClock),
        )),
        Arc::new(SystemClock),
    )))
}
