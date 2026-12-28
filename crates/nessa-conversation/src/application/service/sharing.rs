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
    share_guard: Arc<tokio::sync::RwLock<()>>,
    registry_fence: OnceLock<Arc<dyn nessa_auth_ports::application::ports::RegistryFence>>,
    share_rows: OnceLock<Arc<dyn nessa_auth_ports::application::resource_shares::ShareRows>>,
    shared_turns: Arc<Notify>,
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
