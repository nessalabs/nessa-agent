use nessa_auth_ports::domain::MembershipRole;
use nessa_auth_ports::{
    application::ports::AccessError, application::ports::AccessReader, application::ports::Clock,
};
use nessa_auth_ports::{
    application::session::AuthenticatedSession, application::session::ReadCurrentSession,
};

use super::{ConversationCaller, RulePrincipal};

impl ConversationCaller {
    pub fn signed_in(session: &AuthenticatedSession, action_id: String) -> Self {
        let context = session.context();
        Self {
            organization_id: context.organization_id().clone(),
            principal_id: context.principal_id().clone(),
            surface_id: context.credential_id().as_str().to_owned(),
            action_id,
            person: None,
        }
    }
}

impl RulePrincipal {
    pub async fn current(
        access: &dyn AccessReader,
        clock: &dyn Clock,
        session: &AuthenticatedSession,
    ) -> Result<Self, AccessError> {
        let current = ReadCurrentSession { access, clock }
            .execute(session)
            .await?;
        Ok(match current.membership.role() {
            MembershipRole::Admin => Self::Owner,
            MembershipRole::Member => Self::Grant,
        })
    }
}
