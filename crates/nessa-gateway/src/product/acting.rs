use nessa_auth::application::session::AuthenticatedSession;
use nessa_auth::domain::PrincipalId;
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::domain::agent_execution::executions::SharedInitiator;

use super::state::ProductRouteState;
use crate::conversation::application::{
    binding_of, CommandStanding, ConversationCaller, ConversationError, ConversationService,
};

pub(super) enum ActsAs {
    Themselves,
    OwnerOf(PrincipalId),
    Shared(CommandStanding),
}

impl ActsAs {
    pub(super) async fn through_a_grant(
        state: &ProductRouteState,
        session: &AuthenticatedSession,
    ) -> Self {
        let Some((receivers, _, _)) = state.reads.passive_read.as_ref() else {
            return Self::Themselves;
        };
        match binding_of(receivers.as_ref(), session.context()).await {
            Ok(Some(binding)) => Self::OwnerOf(binding.owner_id),
            _ => Self::Themselves,
        }
    }

    pub(super) async fn through_a_share(
        service: &ConversationService,
        chat: &ConversationId,
        person: SharedInitiator,
    ) -> Result<Self, ConversationError> {
        let acting = service.owner_principal(chat).await?;
        Ok(Self::Shared(CommandStanding::Shared { person, acting }))
    }

    pub(super) fn opens(&self, themselves: ConversationCaller) -> ConversationCaller {
        match self {
            Self::Themselves => themselves,
            Self::OwnerOf(owner) => ConversationCaller {
                principal_id: owner.clone(),
                ..themselves
            },
            Self::Shared(standing) => standing.opened(themselves).0,
        }
    }
}
