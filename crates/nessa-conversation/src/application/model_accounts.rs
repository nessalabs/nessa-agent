use async_trait::async_trait;
use nessa_agent_launch::protocol::{Payer, PayerKind};
use nessa_agent_launch::spec::EgressProvider;
use nessa_auth_ports::{domain::GroupId, domain::OrganizationId};
use nessa_deployment_core::Revision;
use nessa_mcp_authorization::application::team_connectors::TeamStoreError;
use std::collections::{BTreeMap, BTreeSet};

pub const PROVIDERS: [EgressProvider; 2] = [EgressProvider::Anthropic, EgressProvider::Openai];

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ModelAccount {
    pub group: GroupId,
    pub keys: BTreeSet<EgressProvider>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ModelAccounts {
    pub revision: Revision,
    pub accounts: BTreeMap<GroupId, ModelAccount>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ModelAccountChange {
    KeySet {
        group: GroupId,
        provider: EgressProvider,
    },
    KeyCleared {
        group: GroupId,
        provider: EgressProvider,
    },
}

impl ModelAccountChange {
    pub fn group(&self) -> &GroupId {
        match self {
            Self::KeySet { group, .. } | Self::KeyCleared { group, .. } => group,
        }
    }

    pub fn provider(&self) -> EgressProvider {
        match self {
            Self::KeySet { provider, .. } | Self::KeyCleared { provider, .. } => *provider,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ModelAccountApplied {
    Committed(Revision),
    Repeated(Revision),
    Stale(Revision),
    Reused,
}

#[async_trait]
pub trait ModelAccountStore: Send + Sync {
    async fn read(&self, organization: &OrganizationId) -> Result<ModelAccounts, TeamStoreError>;

    async fn replayed(
        &self,
        organization: &OrganizationId,
        request: &str,
        change: &ModelAccountChange,
        fingerprint: &str,
    ) -> Result<Option<ModelAccountApplied>, TeamStoreError>;

    async fn apply(
        &self,
        organization: &OrganizationId,
        expected: Revision,
        request: &str,
        change: ModelAccountChange,
        fingerprint: &str,
    ) -> Result<ModelAccountApplied, TeamStoreError>;
}

impl ModelAccounts {
    pub fn empty() -> Self {
        Self {
            revision: Revision::new(0),
            accounts: BTreeMap::new(),
        }
    }

    pub fn keys(&self, group: &GroupId) -> BTreeSet<EgressProvider> {
        self.accounts
            .get(group)
            .map(|account| account.keys.clone())
            .unwrap_or_default()
    }

    pub fn has_key(&self, group: &GroupId, provider: EgressProvider) -> bool {
        self.accounts
            .get(group)
            .is_some_and(|account| account.keys.contains(&provider))
    }

    pub fn apply(&self, change: &ModelAccountChange) -> Self {
        let mut next = self.clone();
        next.revision = Revision::new(self.revision.get() + 1);
        let group = change.group().clone();
        let account = next
            .accounts
            .entry(group.clone())
            .or_insert_with(|| ModelAccount {
                group,
                keys: BTreeSet::new(),
            });
        match change {
            ModelAccountChange::KeySet { provider, .. } => {
                account.keys.insert(*provider);
            }
            ModelAccountChange::KeyCleared { provider, .. } => {
                account.keys.remove(provider);
            }
        }
        next.accounts.retain(|_, account| !account.keys.is_empty());
        next
    }

    pub fn falls_back(&self, group: &GroupId, root: &GroupId) -> bool {
        group != root
            && PROVIDERS
                .iter()
                .any(|provider| !self.has_key(group, *provider) && self.has_key(root, *provider))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PayerMissing;

pub fn payer(
    accounts: &ModelAccounts,
    owning: &GroupId,
    root: &GroupId,
    provider: EgressProvider,
) -> Result<Payer, PayerMissing> {
    let kind = |group: &GroupId| {
        if group == root {
            PayerKind::Organization
        } else {
            PayerKind::Team
        }
    };
    if accounts.has_key(owning, provider) {
        return Ok(Payer {
            kind: kind(owning),
            group: owning.as_str().to_owned(),
            fallback: false,
        });
    }
    if accounts.has_key(root, provider) {
        return Ok(Payer {
            kind: PayerKind::Organization,
            group: root.as_str().to_owned(),
            fallback: owning != root,
        });
    }
    Err(PayerMissing)
}

#[cfg(test)]
#[path = "../../tests/conversation/model_accounts.rs"]
mod tests;
