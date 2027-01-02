use std::sync::Arc;

use crate::github::{LiveChoice, LiveEvents, LiveNow, LiveUnread, NotChosen};
use crate::github_relay::application::LiveEvents as Relay;
use crate::github_relay::domain::Failure;
use async_trait::async_trait;

pub struct RelayEvents(pub Arc<Relay>);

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
#[path = "../../../tests/github_relay/relay_events.rs"]
mod tests;
