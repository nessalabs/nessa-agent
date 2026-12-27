use super::{
    ports::{AccessError, AccessReader, Clock, Decision, PolicyEvaluator},
    session::AuthenticatedSession,
};
use crate::domain::{Action, Resource};

pub struct AuthorizeAction<'a> {
    pub access: &'a dyn AccessReader,
    pub clock: &'a dyn Clock,
    pub policy: &'a dyn PolicyEvaluator,
}
impl AuthorizeAction<'_> {
    pub async fn execute(
        &self,
        session: &AuthenticatedSession,
        action: &Action,
        resource: &Resource,
    ) -> Result<Decision, AccessError> {
        let snapshot = super::session::ReadCurrentSession {
            access: self.access,
            clock: self.clock,
        }
        .execute(session)
        .await?;
        self.policy
            .evaluate(session.context(), action, resource, &snapshot)
    }
}
