use super::ConversationService;
use crate::application::{ArtifactListingIndex, ConversationError, ListedArtifact, Replaced};
use nessa_protocol::conversation::domain::ConversationId;
use std::sync::Arc;
use std::time::Duration;

const SWEEP: Duration = Duration::from_secs(30);

const LOCK_WAIT: Duration = Duration::from_secs(5);

const RETRY_CAP: Duration = Duration::from_secs(600);

const HELD_POLL: Duration = Duration::from_millis(200);

impl ConversationService {
    pub fn bind_artifact_listing(&self, index: Arc<ArtifactListingIndex>) {
        let _ = self.inner.artifact_listing.set(index);
    }

    pub async fn run_artifact_listing(&self) {
        let Some(index) = self.inner.artifact_listing.get().cloned() else {
            return;
        };
        let mut failed = Failed::default();
        loop {
            if index.held() {
                nessa_timer::clock::sleep(HELD_POLL).await;
                continue;
            }
            let woken = index.woken();
            tokio::pin!(woken);
            woken.as_mut().enable();
            match index.store().owed().await {
                Ok(owed) => {
                    failed.keep_only(&owed);
                    for conversation in owed {
                        if index.held() {
                            break;
                        }
                        if !failed.due(&index, &conversation).await {
                            continue;
                        }
                        match self.drain_listing(&index, &conversation).await {
                            Ok(Replaced::Cleared) => failed.forget(&conversation),
                            Ok(Replaced::StillOwed) => {}
                            Err(failure) => failed.failed(&index, conversation, failure).await,
                        }
                    }
                }
                Err(error) => {
                    tracing::warn!(%error, "the Library listing's owed chats could not be read");
                }
            }
            if index.held() {
                continue;
            }
            tokio::select! {
                () = &mut woken => {}
                () = nessa_timer::clock::sleep(SWEEP) => {}
            }
        }
    }

    pub(crate) async fn drain_listing(
        &self,
        index: &ArtifactListingIndex,
        conversation: &str,
    ) -> Result<Replaced, DrainFailed> {
        let (token, heads) = {
            let Ok(_chat) = nessa_timer::clock::timeout(LOCK_WAIT, index.lock(conversation)).await
            else {
                return Ok(Replaced::StillOwed);
            };
            let token = match index.store().owed_token(conversation).await {
                Ok(Some(token)) => token,
                Ok(None) => return Ok(Replaced::Cleared),
                Err(error) => return Err(DrainFailed { error, token: None }),
            };
            let heads = match ConversationId::new(conversation) {
                Ok(id) => match self.committed_artifacts(&id).await {
                    Ok(records) => ListedArtifact::heads(&records),
                    Err(error) => {
                        return Err(DrainFailed {
                            error,
                            token: Some(token),
                        })
                    }
                },
                Err(_) => Vec::new(),
            };
            (token, heads)
        };
        index
            .store()
            .replace(conversation, heads, token)
            .await
            .map_err(|error| DrainFailed {
                error,
                token: Some(token),
            })
    }
}

#[derive(Debug)]
pub(crate) struct DrainFailed {
    pub(crate) error: ConversationError,
    pub(crate) token: Option<crate::application::OwedToken>,
}

#[derive(Default)]
struct Failed(std::collections::HashMap<String, Retry>);

struct Retry {
    token: Option<crate::application::OwedToken>,
    next: nessa_timer::clock::Instant,
    wait: Duration,
}

impl Failed {
    async fn due(&self, index: &ArtifactListingIndex, conversation: &str) -> bool {
        let Some(retry) = self.0.get(conversation) else {
            return true;
        };
        if nessa_timer::clock::now() >= retry.next {
            return true;
        }
        match index.store().owed_token(conversation).await {
            Ok(token) => token != retry.token,
            Err(_) => false,
        }
    }

    fn keep_only(&mut self, owed: &[String]) {
        if self.0.is_empty() {
            return;
        }
        let owed: std::collections::HashSet<&str> = owed.iter().map(String::as_str).collect();
        self.0
            .retain(|conversation, _| owed.contains(conversation.as_str()));
    }

    fn forget(&mut self, conversation: &str) {
        self.0.remove(conversation);
    }

    async fn failed(
        &mut self,
        index: &ArtifactListingIndex,
        conversation: String,
        failure: DrainFailed,
    ) {
        let error = failure.error;
        let token = match failure.token {
            Some(token) => Some(token),
            None => index.store().owed_token(&conversation).await.ok().flatten(),
        };
        let wait = match self.0.get(&conversation) {
            Some(retry) => {
                tracing::debug!(%error, conversation, "a chat's Library listing still cannot be brought up to date");
                (retry.wait * 2).min(RETRY_CAP)
            }
            None => {
                tracing::warn!(
                    %error,
                    conversation,
                    "a chat's Library listing could not be brought up to date; it stays owed and is tried again later"
                );
                SWEEP
            }
        };
        self.0.insert(
            conversation,
            Retry {
                token,
                next: nessa_timer::clock::now() + wait,
                wait,
            },
        );
    }
}

#[cfg(test)]
#[path = "../../../tests/conversation/artifact_listing_drain.rs"]
mod tests;
