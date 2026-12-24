use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
};

use nessa_types::agents::AgentId;

use crate::agents::application::{
    AgentCredential, AgentCredentialFailure, AgentCredentialKind, AgentCredentialSource,
};
use crate::away_keys::application::{KeyText, KeysInMemory};

pub struct LentAgentCredentials {
    otherwise: Arc<dyn AgentCredentialSource>,
    lent: Mutex<HashMap<AgentId, KeyText>>,
}

impl LentAgentCredentials {
    pub fn new(otherwise: Arc<dyn AgentCredentialSource>) -> Self {
        Self {
            otherwise,
            lent: Mutex::default(),
        }
    }
}

impl KeysInMemory for LentAgentCredentials {
    fn hold(&self, agent: AgentId, key: KeyText) -> bool {
        let mut lent = self.lent.lock().unwrap_or_else(PoisonError::into_inner);
        lent.insert(agent, key.clone()) != Some(key)
    }
}

impl AgentCredentialSource for LentAgentCredentials {
    fn read(&self, agent: AgentId) -> Result<Option<AgentCredential>, AgentCredentialFailure> {
        let lent = self.lent.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(key) = lent.get(&agent).cloned() else {
            drop(lent);
            return self.otherwise.read(agent);
        };
        AgentCredential::new(AgentCredentialKind::ApiKey, key.expose().into())
            .map(Some)
            .map_err(|_| AgentCredentialFailure::Invalid)
    }
}
