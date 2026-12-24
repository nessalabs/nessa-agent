use std::{path::Path, sync::Arc};

use async_trait::async_trait;
use nessa_conversation::application::ConversationService;
use nessa_gateway::product::ProductRouteState;
use nessa_gateway_frame::Routes;
use nessa_gateway_machines::{
    agents::application::AgentReadinessCache,
    away_keys::{
        application::{takes_a_key, AgentsHere, AwayKeys, Borrowing, KeyAudit, KeyEntry},
        infrastructure::{CedarKeyPolicy, DurableKeyAudit, LentAgentCredentials},
    },
    AwayKeysArea,
};
use nessa_types::agents::AgentRegistry;
use nessa_vault::{
    application::{Vault, VaultSecret},
    domain::EntryName,
};

use super::local_auth::{conversation_root, SystemClock};
use crate::core::RunError;

#[derive(Clone)]
pub(super) struct AwayKeyDesk {
    pub(super) keys: Arc<AwayKeys>,
    audit: Arc<dyn KeyAudit>,
}

pub(super) fn compose(namespace: &Path, vault: &Arc<Vault>) -> Result<AwayKeyDesk, RunError> {
    let audit = Arc::new(DurableKeyAudit::new(
        conversation_root(namespace).join("audit").join("away-keys"),
        Arc::new(SystemClock),
    ));
    let registry = AgentRegistry::compiled();
    let entries = registry.ids().filter(|agent| takes_a_key(*agent));
    let entries = entries.map(|agent| {
        let name = EntryName::new(format!("away-key-{}", agent.name()));
        KeyEntry {
            agent,
            entry: Arc::new(VaultSecret::new(
                vault.clone(),
                name.expect("an agent's name fits a vault entry"),
            )),
        }
    });
    let policy = CedarKeyPolicy::new()
        .map_err(|_| RunError::Agent("the policy for lent keys did not load".into()))?;
    Ok(AwayKeyDesk {
        keys: Arc::new(AwayKeys::new(
            entries.collect(),
            Arc::new(policy),
            audit.clone(),
        )),
        audit,
    })
}

struct Here {
    conversations: Option<ConversationService>,
    readiness: Arc<AgentReadinessCache>,
}

#[async_trait]
impl AgentsHere for Here {
    async fn start_again_on_the_new_key(&self) {
        if let Some(conversations) = &self.conversations {
            conversations.park_every_idle_agent().await;
        }
        self.readiness.refresh();
    }
}

pub(super) fn routes(
    desk: AwayKeyDesk,
    lent: Arc<LentAgentCredentials>,
    product: &ProductRouteState,
    conversations: Option<ConversationService>,
) -> Routes {
    let here = Arc::new(Here {
        conversations,
        readiness: product.agent_readiness.clone(),
    });
    AwayKeysArea {
        keys: desk.keys,
        borrowing: Arc::new(Borrowing::new(lent, here, desk.audit)),
    }
    .routes()
}
