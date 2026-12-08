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
        crate::secrets::read_macos(service, &account)
            .map(|found| found.map(Zeroizing::new))
            .map_err(|_| KeyFailed)
    }

    fn write(&self, agent: AgentId, id: &AgentAccountId, key: &[u8]) -> Result<(), KeyFailed> {
        let (service, account) = self.item(agent, id)?;
        crate::secrets::write_macos(service, &account, key).map_err(|_| KeyFailed)
    }

    fn delete(&self, agent: AgentId, id: &AgentAccountId) -> Result<(), KeyFailed> {
        let (service, account) = self.item(agent, id)?;
        crate::secrets::delete_macos(service, &account).map_err(|_| KeyFailed)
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
mod tests {
    use super::*;

    fn keys() -> KeychainAccountKeys {
        KeychainAccountKeys::new(CredentialNamespace::new("ci".into(), Some("one".into())).unwrap())
    }

    #[test]
    fn each_account_has_its_own_item_beside_the_agents_stored_key() {
        let one = AgentAccountId::parse("acct_abcdefghij").unwrap();
        let two = AgentAccountId::parse("acct_abcdefghik").unwrap();
        let keys = keys();
        assert_eq!(
            keys.item(AgentId::CLAUDE, &one),
            Ok((
                "so.nessa.agent-credentials",
                "ci:one:claude-api-key-acct_abcdefghij".to_owned()
            ))
        );
        assert_ne!(
            keys.item(AgentId::CLAUDE, &one),
            keys.item(AgentId::CLAUDE, &two)
        );
        assert_eq!(
            keys.item(AgentId::CODEX, &one),
            Err(KeyFailed),
            "Codex keeps no key"
        );
    }

    /// Writes, reads and deletes one disposable item in the real login
    /// keychain, under a unique instance.
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "writes a disposable item to the current macOS login keychain"]
    fn a_key_round_trips_through_the_login_keychain() {
        let nonce = nessa_timer::clock::wall_now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let keys = KeychainAccountKeys::new(
            CredentialNamespace::new("ci".into(), Some(format!("accounts-{nonce}"))).unwrap(),
        );
        let id = AgentAccountId::parse("acct_abcdefghij").unwrap();
        keys.write(AgentId::CLAUDE, &id, b"disposable-key").unwrap();
        let read = keys.read(AgentId::CLAUDE, &id);
        keys.delete(AgentId::CLAUDE, &id).unwrap();
        let gone = keys.read(AgentId::CLAUDE, &id);
        assert_eq!(
            read.unwrap().as_deref().map(Vec::as_slice),
            Some(&b"disposable-key"[..])
        );
        assert_eq!(gone, Ok(None));
    }
}
