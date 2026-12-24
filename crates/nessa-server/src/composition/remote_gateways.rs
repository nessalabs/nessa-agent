use std::{path::Path, sync::Arc};

use super::local_auth::{conversation_root, SystemClock};
use nessa_auth::application::ports::Clock;
use nessa_gateway_machines::remote_gateways::application::RemoteGateways;
use nessa_gateway_machines::remote_gateways::infrastructure::{
    DurableRemoteAudit, LoopbackPorts, VaultRemoteStore,
};

pub(super) fn compose(
    namespace: &Path,
    vault: Arc<nessa_vault::application::Vault>,
) -> Arc<RemoteGateways> {
    let entry = nessa_vault::application::VaultSecret::new(
        vault,
        nessa_vault::domain::EntryName::new("remote-gateways").expect("static vault entry"),
    );
    Arc::new(RemoteGateways::new(
        Arc::new(VaultRemoteStore(Arc::new(entry))),
        Arc::new(LoopbackPorts),
        Arc::new(DurableRemoteAudit::new(
            conversation_root(namespace)
                .join("audit")
                .join("remote-gateways"),
            Arc::new(SystemClock),
        )),
        Arc::new(|| SystemClock.unix_seconds()),
        Arc::new(|| uuid::Uuid::new_v4().to_string()),
    ))
}
