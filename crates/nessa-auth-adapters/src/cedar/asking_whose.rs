use std::sync::Arc;

use nessa_auth::{
    application::ports::{AccessError, AccessSnapshot, Decision, PolicyEvaluator},
    domain::{Action, AuthContext, MembershipId, Resource},
    for_stores::{with_owner_membership, with_panel_membership},
};

pub(crate) struct AskingWhose {
    pub(crate) owner: MembershipId,
    pub(crate) panel: MembershipId,
    pub(crate) policy: Arc<dyn PolicyEvaluator>,
}

impl PolicyEvaluator for AskingWhose {
    fn evaluate(
        &self,
        context: &AuthContext,
        action: &Action,
        resource: &Resource,
        snapshot: &AccessSnapshot,
    ) -> Result<Decision, AccessError> {
        let owned = with_owner_membership(resource.clone(), self.owner.clone());
        let theirs = with_panel_membership(owned, self.panel.clone());
        self.policy.evaluate(context, action, &theirs, snapshot)
    }
}
