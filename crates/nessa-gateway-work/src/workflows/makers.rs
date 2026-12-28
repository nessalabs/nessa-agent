use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth_ports::domain::{OrganizationId, Owner as WorkOwner, PrincipalId};
use nessa_conversation::application::{ConversationCaller, ConversationError, ConversationService};
use nessa_session_view::domain::ConversationId;
use nessa_workflows::{
    application::{Makers, StoreProblem},
    domain::Owner,
};

pub struct ServiceMakers(pub Arc<ConversationService>);

fn unavailable(problem: impl std::fmt::Debug) -> StoreProblem {
    StoreProblem::Unavailable(format!("{problem:?}"))
}

#[async_trait]
impl Makers for ServiceMakers {
    async fn may_start(&self, owner: &Owner, maker: &str) -> Result<bool, StoreProblem> {
        let organization = OrganizationId::new(&owner.organization).map_err(unavailable)?;
        let person = PrincipalId::new(&owner.person).map_err(unavailable)?;
        let maker = PrincipalId::new(maker).map_err(unavailable)?;
        let owner = WorkOwner::person(organization, person);
        let may = self.0.may_start_due_workflow(&owner, &maker).await;
        may.map_err(unavailable)
    }

    async fn may_ask_in(
        &self,
        owner: &Owner,
        maker: &str,
        session: &str,
    ) -> Result<bool, StoreProblem> {
        let Ok(session) = ConversationId::new(session) else {
            return Ok(false);
        };
        let caller = ConversationCaller {
            organization_id: OrganizationId::new(&owner.organization).map_err(unavailable)?,
            principal_id: PrincipalId::new(maker).map_err(unavailable)?,
            surface_id: "workflows".into(),
            action_id: "ask-in".into(),
            person: None,
        };
        match self.0.admits_sender(&session, &caller).await {
            Ok(()) => Ok(true),
            Err(problem @ (ConversationError::Unavailable | ConversationError::Storage(_))) => {
                Err(unavailable(problem))
            }
            Err(_) => Ok(false),
        }
    }
}
