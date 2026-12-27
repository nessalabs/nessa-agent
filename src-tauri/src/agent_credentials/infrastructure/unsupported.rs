use nessa_agent_credentials::{AgentCredential, CredentialAgent, CredentialNamespace};

use crate::agent_credentials::application::{AgentCredentialStore, CredentialStoreFailure};
use crate::agent_credentials::domain::value_objects::CredentialSaveTarget;

pub struct LocalAgentCredentialStore;

impl LocalAgentCredentialStore {
    pub fn new(_: CredentialNamespace) -> Self {
        Self
    }
}

impl AgentCredentialStore for LocalAgentCredentialStore {
    fn target(&self, _: CredentialAgent) -> Result<CredentialSaveTarget, CredentialStoreFailure> {
        Err(CredentialStoreFailure::Unavailable)
    }

    fn save_api_key(
        &self,
        _: &CredentialSaveTarget,
        _: &AgentCredential,
    ) -> Result<(), CredentialStoreFailure> {
        Err(CredentialStoreFailure::Unavailable)
    }
}
