pub(super) mod principals;
pub(super) mod resource_shares;
pub(super) mod shared_chats;
pub(super) mod shared_use;
pub(super) mod team_connector_use;
pub(super) mod team_models;
pub(super) mod team_profiles;
pub(super) mod team_registry;

use std::sync::{Arc, OnceLock};
use tokio::sync::Notify;

pub(super) struct SharingState {
    connector_use_audit: OnceLock<Arc<dyn crate::application::ConnectorUseAudit>>,
    team_profiles: OnceLock<crate::application::agent_profiles::TeamProfiles>,
    resource_shares: OnceLock<Arc<dyn crate::application::ResourceShares>>,
    org_links: OnceLock<Arc<dyn crate::application::OrgLinkStore>>,
    issue_shares: OnceLock<Arc<dyn crate::application::IssueShareAdmission>>,
    /// Every share write takes the write side; every check of a person a
    /// share lets use a chat takes the read side, with the registry's steady
    /// side first, and starts what it admits before letting go
    /// (`shared_use`).
    share_guard: Arc<tokio::sync::RwLock<()>>,
    /// The registry held still across such a check. Unbound, no group
    /// membership can change anyway.
    registry_fence: OnceLock<Arc<dyn nessa_auth::application::ports::RegistryFence>>,
    /// The share rows that reach a chat, for the end times its shared turns
    /// rest on. The policy reads them itself for every decision.
    share_rows: OnceLock<Arc<dyn nessa_auth::application::resource_shares::ShareRows>>,
    /// Woken when a shared turn starts or the registry moves, so the turns
    /// shares started are asked again (`shared_use::settle_shared_turns`).
    shared_turns: Arc<Notify>,
    /// Governed principals' gates: what each keeps and runs, and whether it
    /// is fenced (`principals`).
    principals: principals::Principals,
}

impl SharingState {
    pub(super) fn new() -> Self {
        Self {
            connector_use_audit: OnceLock::new(),
            team_profiles: OnceLock::new(),
            resource_shares: OnceLock::new(),
            org_links: OnceLock::new(),
            issue_shares: OnceLock::new(),
            share_guard: Arc::new(tokio::sync::RwLock::new(())),
            registry_fence: OnceLock::new(),
            share_rows: OnceLock::new(),
            shared_turns: Arc::new(Notify::new()),
            principals: principals::Principals::default(),
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/conversation/shared_reads.rs"]
mod shared_reads_tests;
