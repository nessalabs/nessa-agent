//! The drain of the Library's listing (`artifact_listing.rs`,
//! `docs/state/services/gateway/artifact-index.md`): the one writer of its
//! rows, reading state and never events.

use super::ConversationService;
use crate::application::{ArtifactListingIndex, ConversationError, ListedArtifact, Replaced};
use nessa_protocol::conversation::domain::ConversationId;
use std::sync::Arc;
use std::time::Duration;

/// How long the drain waits for a wake before it looks at the owed marks
/// again: a chat a failed drain left owed is tried again at least this
/// often.
const SWEEP: Duration = Duration::from_secs(30);

/// Longest the drain waits for a chat's lock. A write still running past it
/// leaves the chat owed for a later pass, so one stuck save never stops the
/// drain of every other chat.
const LOCK_WAIT: Duration = Duration::from_secs(5);

/// Longest a chat whose drain keeps failing waits before it is tried again
/// without a write of its own.
const RETRY_CAP: Duration = Duration::from_secs(600);

/// How often a drain an eval world holds back looks whether it may go on.
const HELD_POLL: Duration = Duration::from_millis(200);

impl ConversationService {
    /// Bind the Library's listing. Composition binds it only on a local
    /// store; unbound, `run_artifact_listing` returns at once.
    pub fn bind_artifact_listing(&self, index: Arc<ArtifactListingIndex>) {
        let _ = self.inner.artifact_listing.set(index);
    }

    /// Drain every owed chat, then each time a write wakes it, and at least
    /// every [`SWEEP`], for as long as the gateway runs. One chat is drained
    /// at a time, so two drains of one chat never land out of order.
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
            // Armed before the owed read: a write that marks a chat after
            // the read wakes this loop rather than waiting out the sweep.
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
            // Held back mid-pass: wait at the top, where the hold is polled,
            // not out the sweep.
            if index.held() {
                continue;
            }
            tokio::select! {
                () = &mut woken => {}
                () = nessa_timer::clock::sleep(SWEEP) => {}
            }
        }
    }

    /// Bring one chat's rows up to its committed snapshot. The owed token
    /// and the heads are read under the listing's lock of the chat, so no
    /// write of the chat sits between its owed mark and its end while they
    /// are read; the rows are replaced after the lock is let go, and the
    /// mark is cleared only if it still holds the token read.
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
            // Only the decorator and the seed write keys, each a conversation
            // id; one that names none holds no artifacts.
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

/// A drain that did not finish, with the owed token it read, if it got that
/// far: a write after the read marks a newer token, which makes the chat due
/// again at once.
#[derive(Debug)]
pub(crate) struct DrainFailed {
    pub(crate) error: ConversationError,
    pub(crate) token: Option<crate::application::OwedToken>,
}

/// Chats whose last drain failed: the heads could not be read (the history
/// is of another version, damaged, or its freshness is not known yet) or the
/// listing could not be written. Such a chat keeps its last rows and stays
/// owed. It is drained again as soon as a write marks it with a new token,
/// and otherwise after a wait that starts at [`SWEEP`] and doubles to
/// [`RETRY_CAP`], so one unreadable chat does not cost a read and a warning
/// on every wake. Only pacing lives here: losing it on a restart just tries
/// every owed chat again.
#[derive(Default)]
struct Failed(std::collections::HashMap<String, Retry>);

struct Retry {
    token: Option<crate::application::OwedToken>,
    next: nessa_timer::clock::Instant,
    wait: Duration,
}

impl Failed {
    /// Whether `conversation` should be drained on this pass.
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

    /// Drop chats that are no longer owed: written, drained or erased.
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
        // The token the drain read: a mark after it is newer and due at once.
        // A drain that failed before reading one takes the current token.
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
