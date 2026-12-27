use std::sync::Arc;

use async_trait::async_trait;
use nessa_gateway_work::github_relay::application::LiveEvents as Relay;
use nessa_gateway_work::github_relay::domain::Failure;
use nessa_gateway_work::github::{LiveChoice, LiveEvents, LiveNow, LiveUnread, NotChosen};

pub(super) struct RelayEvents(pub(super) Arc<Relay>);

#[async_trait]
impl LiveEvents for RelayEvents {
    async fn now(&self) -> Result<LiveNow, LiveUnread> {
        let (enabled, repositories, gaps) = self.0.status().await.map_err(|failure| {
            if failure == Failure::VaultLocked {
                LiveUnread::VaultLocked
            } else {
                LiveUnread::Unavailable
            }
        })?;
        Ok(LiveNow {
            enabled,
            repositories,
            gaps,
        })
    }

    async fn choose(&self, choice: LiveChoice) -> Result<(), NotChosen> {
        self.0
            .set(
                choice.generation,
                choice.enabled,
                &choice.initiator,
                choice.accept_gaps,
            )
            .await
            .map_err(not_chosen)
    }
}

fn not_chosen(failure: Failure) -> NotChosen {
    match failure {
        Failure::Capacity => NotChosen::Full,
        Failure::VaultLocked => NotChosen::VaultLocked,
        Failure::Storage => NotChosen::Lost,
        Failure::UnconfiguredStage
        | Failure::CredentialsUnavailable
        | Failure::IdentityChanged
        | Failure::StageMismatch
        | Failure::CatchUpPending
        | Failure::Forbidden
        | Failure::Offline
        | Failure::RateLimited
        | Failure::InvalidResponse
        | Failure::CursorChanged
        | Failure::Gap(_) => NotChosen::Refused,
    }
}

#[cfg(test)]
#[path = "../../tests/composition/github_live.rs"]
mod tests;
