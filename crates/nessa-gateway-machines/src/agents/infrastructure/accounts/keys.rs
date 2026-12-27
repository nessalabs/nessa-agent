//! `apiKey` accounts' keys in the Nessa keychain: one item per account, the
//! agent's own key item name with the account id after it, in the same
//! service and stage as Nessa's stored key. Only the account registry writes
//! or deletes one. The gateway writes the item itself, so it reads it back
//! without asking. A gateway with no keychain takes no key.

use super::super::agent_credentials::account_key_item;
use crate::agents::application::{AccountKeys, KeyFailed};
use nessa_agent_credentials::CredentialNamespace;
use nessa_types::agents::accounts::AgentAccountId;
use nessa_types::agents::AgentId;
use zeroize::Zeroizing;

/// The person's login keychain, under the gateway's credential namespace.
pub struct KeychainAccountKeys {
    namespace: CredentialNamespace,
}

impl KeychainAccountKeys {
    pub fn new(namespace: CredentialNamespace) -> Self {
        Self { namespace }
    }

    fn item(
        &self,
        agent: AgentId,
        id: &AgentAccountId,
    ) -> Result<(&'static str, String), KeyFailed> {
        account_key_item(&self.namespace, agent, id.as_str()).ok_or(KeyFailed)
    }
}

#[cfg(target_os = "macos")]
impl AccountKeys for KeychainAccountKeys {
    fn read(
        &self,
        agent: AgentId,
        id: &AgentAccountId,
    ) -> Result<Option<Zeroizing<Vec<u8>>>, KeyFailed> {
        let (service, account) = self.item(agent, id)?;
        nessa_keychain::read_macos(service, &account)
            .map(|found| found.map(Zeroizing::new))
            .map_err(|_| KeyFailed)
    }

    fn write(&self, agent: AgentId, id: &AgentAccountId, key: &[u8]) -> Result<(), KeyFailed> {
        let (service, account) = self.item(agent, id)?;
        nessa_keychain::write_macos(service, &account, key).map_err(|_| KeyFailed)
    }

    fn delete(&self, agent: AgentId, id: &AgentAccountId) -> Result<(), KeyFailed> {
        let (service, account) = self.item(agent, id)?;
        nessa_keychain::delete_macos(service, &account).map_err(|_| KeyFailed)
    }
}

#[cfg(not(target_os = "macos"))]
impl AccountKeys for KeychainAccountKeys {
    fn read(
        &self,
        agent: AgentId,
        id: &AgentAccountId,
    ) -> Result<Option<Zeroizing<Vec<u8>>>, KeyFailed> {
        self.item(agent, id)?;
        Ok(None)
    }

    fn write(&self, agent: AgentId, id: &AgentAccountId, _: &[u8]) -> Result<(), KeyFailed> {
        self.item(agent, id)?;
        Err(KeyFailed)
    }

    fn delete(&self, agent: AgentId, id: &AgentAccountId) -> Result<(), KeyFailed> {
        self.item(agent, id)?;
        Ok(())
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/agent_account_keys.rs"]
mod tests;
