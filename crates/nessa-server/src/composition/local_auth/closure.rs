use nessa_auth::{
    application::{
        group_admin::{GroupClosure, GroupClosureReader},
        ports::AccessError,
    },
    domain::{OrganizationId, PrincipalId},
};
use nessa_auth_adapters::local::{GroupStore, RegistryFile};
use std::sync::{Arc, Weak};

pub(super) fn live_closure(file: &Arc<RegistryFile>) -> Arc<dyn GroupClosureReader> {
    Arc::new(LiveClosure(Arc::downgrade(file)))
}

struct LiveClosure(Weak<RegistryFile>);

impl GroupClosureReader for LiveClosure {
    fn closure(
        &self,
        organization: &OrganizationId,
        principal: &PrincipalId,
    ) -> Result<GroupClosure, AccessError> {
        let file = self.0.upgrade().ok_or(AccessError::Unavailable)?;
        GroupStore::new(file).closure(organization, principal)
    }
}
