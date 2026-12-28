pub(super) mod principals;
pub(super) mod resource_shares;
pub(super) mod shared_chats;
pub(super) mod shared_use;
pub(super) mod team_connector_use;
pub(super) mod team_models;
pub(super) mod team_profiles;
pub(super) mod team_registry;

use super::wiring::SharedUseWiring;
use std::sync::Arc;
use tokio::sync::Notify;

pub(super) struct SharingState {
    connector_use_audit: Option<Arc<dyn crate::application::ConnectorUseAudit>>,
    team_profiles: Option<crate::application::agent_profiles::TeamProfiles>,
    resource_shares: Option<Arc<dyn crate::application::ResourceShares>>,
    org_links: Option<Arc<dyn crate::application::OrgLinkStore>>,
    issue_shares: Option<Arc<dyn crate::application::IssueShareAdmission>>,
    share_guard: Arc<tokio::sync::RwLock<()>>,
    registry_fence: Option<Arc<dyn nessa_auth_ports::application::ports::RegistryFence>>,
    share_rows: Option<Arc<dyn nessa_auth_ports::application::resource_shares::ShareRows>>,
    shared_turns: Arc<Notify>,
    principals: principals::Principals,
}

impl SharingState {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new(
        connector_use_audit: Option<Arc<dyn crate::application::ConnectorUseAudit>>,
        team_profiles: Option<crate::application::agent_profiles::TeamProfiles>,
        resource_shares: Option<Arc<dyn crate::application::ResourceShares>>,
        org_links: Option<Arc<dyn crate::application::OrgLinkStore>>,
        issue_shares: Option<Arc<dyn crate::application::IssueShareAdmission>>,
        shared_use: Option<SharedUseWiring>,
        principal_admission: Option<Arc<dyn principals::PrincipalAdmission>>,
    ) -> Self {
        let shared_turns = Arc::new(Notify::new());
        let (registry_fence, share_rows) = match shared_use {
            Some(shared) => {
                shared_use::follow_auth_revisions(&shared_turns, shared.revisions.as_ref());
                (Some(shared.fence), Some(shared.rows))
            }
            None => (None, None),
        };
        Self {
            connector_use_audit,
            team_profiles,
            resource_shares,
            org_links,
            issue_shares,
            share_guard: Arc::new(tokio::sync::RwLock::new(())),
            registry_fence,
            share_rows,
            shared_turns,
            principals: principals::Principals::new(principal_admission),
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/conversation/shared_reads.rs"]
mod shared_reads_tests;
