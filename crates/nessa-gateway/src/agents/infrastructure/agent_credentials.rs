//! Nessa-owned credentials supplied to local agent launches.
//!
//! This source captures standalone Claude environment credentials. Standalone
//! OpenCode captures `OPENCODE_API_KEY` in its static composition profile and
//! never asks this source; packaged agents read stage-scoped Nessa keychain
//! items once composition injects this source into their consumers.

#[cfg(unix)]
use std::os::unix::ffi::OsStrExt;
use std::{
    collections::{BTreeMap, HashMap},
    ffi::OsString,
    sync::LazyLock,
};

use nessa_agent_credentials::{CredentialAgent, CredentialNamespace};
use serde::Deserialize;

use crate::agents::application::{
    AgentCredential, AgentCredentialFailure, AgentCredentialKind, AgentCredentialSource,
};
use nessa_protocol::agents::AgentId;

const CREDENTIALS_JSON: &str =
    include_str!("../../../../../protocol/defaults/agent-credentials.json");

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CredentialItems {
    service: String,
    accounts: BTreeMap<String, String>,
}

static ITEMS: LazyLock<CredentialItems> = LazyLock::new(|| {
    serde_json::from_str(CREDENTIALS_JSON)
        .expect("bundled agent-credentials.json must describe keychain items")
});

/// The keychain item of `agent`'s account `id`'s key: the agent's own item
/// name with the id after it, in `namespace`. None for an agent Nessa keeps
/// no key for.
pub(in crate::agents) fn account_key_item(
    namespace: &CredentialNamespace,
    agent: AgentId,
    id: &str,
) -> Option<(&'static str, String)> {
    let agent = CredentialAgent::of(agent)?;
    let item = ITEMS.accounts.get(agent.as_str())?;
    let account = namespace.account(&format!("{item}-{id}")).ok()?;
    Some((ITEMS.service.as_str(), account))
}

trait KeychainReader: Send + Sync {
    fn read(&self, service: &str, account: &str)
        -> Result<Option<Vec<u8>>, AgentCredentialFailure>;
}

/// A credential source available for server composition to select.
pub struct LocalAgentCredentials {
    environment: HashMap<CredentialAgent, (AgentCredentialKind, OsString)>,
    keychain: Box<dyn KeychainReader>,
    namespace: CredentialNamespace,
}

impl LocalAgentCredentials {
    /// Capture standalone environment credentials and the durable keychain namespace.
    pub fn from_environment(namespace: CredentialNamespace) -> Self {
        let mut environment = HashMap::new();
        for agent in CredentialAgent::all() {
            let found = agent.environment().iter().find_map(|(variable, kind)| {
                std::env::var_os(variable).map(|value| (*kind, value))
            });
            if let Some(found) = found {
                environment.insert(agent, found);
            }
        }
        Self {
            environment,
            keychain: platform_keychain(),
            namespace,
        }
    }

    fn account(&self, agent: CredentialAgent) -> Result<String, AgentCredentialFailure> {
        let item = ITEMS
            .accounts
            .get(agent.as_str())
            .ok_or(AgentCredentialFailure::Invalid)?;
        self.namespace
            .account(item)
            .map_err(|_| AgentCredentialFailure::Invalid)
    }
}

impl AgentCredentialSource for LocalAgentCredentials {
    fn read(&self, agent: AgentId) -> Result<Option<AgentCredential>, AgentCredentialFailure> {
        let Some(agent) = CredentialAgent::of(agent) else {
            return Ok(None);
        };
        if let Some((kind, value)) = self.environment.get(&agent) {
            let bytes = os_bytes(value)?;
            return credential(*kind, bytes).map(Some);
        }
        let account = self.account(agent)?;
        self.keychain
            .read(&ITEMS.service, &account)?
            .map(|secret| credential(AgentCredentialKind::ApiKey, secret))
            .transpose()
    }
}

fn credential(
    kind: AgentCredentialKind,
    secret: Vec<u8>,
) -> Result<AgentCredential, AgentCredentialFailure> {
    AgentCredential::new(kind, secret).map_err(|_| AgentCredentialFailure::Invalid)
}

#[cfg(unix)]
fn os_bytes(value: &OsString) -> Result<Vec<u8>, AgentCredentialFailure> {
    Ok(value.as_os_str().as_bytes().to_vec())
}

#[cfg(not(unix))]
fn os_bytes(value: &OsString) -> Result<Vec<u8>, AgentCredentialFailure> {
    value
        .to_str()
        .map(|value| value.as_bytes().to_vec())
        .ok_or(AgentCredentialFailure::Invalid)
}

#[cfg(target_os = "macos")]
struct LoginKeychain;

#[cfg(target_os = "macos")]
impl KeychainReader for LoginKeychain {
    fn read(
        &self,
        service: &str,
        account: &str,
    ) -> Result<Option<Vec<u8>>, AgentCredentialFailure> {
        super::agent_credentials_macos::read(service, account)
    }
}

#[cfg(not(target_os = "macos"))]
struct LoginKeychain;

#[cfg(not(target_os = "macos"))]
impl KeychainReader for LoginKeychain {
    fn read(&self, _: &str, _: &str) -> Result<Option<Vec<u8>>, AgentCredentialFailure> {
        Ok(None)
    }
}

fn platform_keychain() -> Box<dyn KeychainReader> {
    Box::new(LoginKeychain)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_os = "macos")]
    use security_framework::passwords::{delete_generic_password, set_generic_password};
    use std::sync::Mutex;
    #[cfg(target_os = "macos")]
    use std::{process, time::SystemTime};

    struct Keychain {
        answer: Mutex<Result<Option<Vec<u8>>, AgentCredentialFailure>>,
    }
    impl KeychainReader for Keychain {
        fn read(&self, _: &str, _: &str) -> Result<Option<Vec<u8>>, AgentCredentialFailure> {
            self.answer.lock().unwrap().clone()
        }
    }

    fn source(answer: Result<Option<Vec<u8>>, AgentCredentialFailure>) -> LocalAgentCredentials {
        LocalAgentCredentials {
            environment: HashMap::new(),
            keychain: Box::new(Keychain {
                answer: Mutex::new(answer),
            }),
            namespace: CredentialNamespace::new("ci".into(), Some("one".into())).unwrap(),
        }
    }

    #[test]
    fn the_same_source_returns_a_stage_and_instance_scoped_api_key() {
        let source = source(Ok(Some(b"secret".to_vec())));
        let credential = source.read(AgentId::CLAUDE).unwrap().unwrap();
        assert_eq!(credential.kind(), AgentCredentialKind::ApiKey);
        assert_eq!(credential.expose(), "secret");
        assert_eq!(
            source
                .account(CredentialAgent::named("claude").unwrap())
                .unwrap(),
            "ci:one:claude-api-key"
        );
    }

    #[test]
    fn an_unavailable_or_invalid_store_never_claims_a_sign_in() {
        for failure in [
            AgentCredentialFailure::Unavailable,
            AgentCredentialFailure::Invalid,
        ] {
            assert_eq!(
                source(Err(failure)).read(AgentId::CLAUDE).err(),
                Some(failure)
            );
        }
        assert_eq!(
            source(Ok(Some(Vec::new()))).read(AgentId::CLAUDE).err(),
            Some(AgentCredentialFailure::Invalid)
        );
    }

    /// This exercises the packaged source's exact canonical account in the
    /// real login keychain. The unique instance is deleted before assertions.
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "writes a disposable item to the current macOS login keychain"]
    fn packaged_source_reads_its_canonical_disposable_api_key() {
        let nonce = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let instance = format!("boundary-{}-{nonce}", process::id());
        let namespace = CredentialNamespace::new("ci".into(), Some(instance)).unwrap();
        let account = namespace.account(&ITEMS.accounts["claude"]).unwrap();
        set_generic_password(&ITEMS.service, &account, b"disposable-key").unwrap();
        let source = LocalAgentCredentials {
            environment: HashMap::new(),
            keychain: Box::new(LoginKeychain),
            namespace,
        };

        let answer = source.read(AgentId::CLAUDE);
        delete_generic_password(&ITEMS.service, &account).unwrap();

        let credential = answer.unwrap().unwrap();
        assert_eq!(credential.kind(), AgentCredentialKind::ApiKey);
        assert_eq!(credential.expose(), "disposable-key");
    }
}
