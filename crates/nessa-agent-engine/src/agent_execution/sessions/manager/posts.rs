use super::SessionManager;
use nessa_agent_domain::agent_execution::executions::ExecutionId;
use nessa_agent_ports::agent_execution::sessions::SessionChange;

impl SessionManager {
    /// From here on this conversation shows only what its agent posts, under
    /// the same durable save as its events. Answers whether it does now:
    /// `false` for one that had a turn already and shows everything.
    ///
    /// # Errors
    /// [`PostRecordError::NotLoaded`](super::super::PostRecordError::NotLoaded) before the conversation is loaded;
    /// [`PostRecordError::Storage`](super::super::PostRecordError::Storage) when retained but not saved.
    pub async fn show_only_posts(&self) -> Result<bool, super::super::PostRecordError> {
        let mut evidence = self.evidence.lock().await;
        let snapshot = evidence
            .observed()
            .ok_or(super::super::PostRecordError::NotLoaded)?;
        if snapshot.posts.is_none() {
            if !super::super::posts::may_show_only_posts(snapshot) {
                return Ok(false);
            }
            evidence
                .record(vec![SessionChange::PostsOnly])
                .map_err(super::super::PostRecordError::Storage)?;
        }
        self.save_observed(&mut evidence)
            .await
            .map_err(super::super::PostRecordError::Storage)?;
        Ok(true)
    }
    /// Whether this conversation shows only what its agent posts.
    pub async fn shows_only_posts(&self) -> bool {
        self.evidence
            .lock()
            .await
            .observed()
            .is_some_and(|snapshot| snapshot.posts.is_some())
    }
    /// The newest saved post made since `message` was taken, in the turn it started
    /// or was sent into.
    pub async fn last_post_since(&self, message: &ExecutionId) -> Option<super::super::PostText> {
        self.read_snapshot(|snapshot| {
            super::super::posts::last_since(snapshot, message).map(|post| post.text.clone())
        })
        .await
        .flatten()
    }
    /// Record that `turn`'s agent posted `text`, and save it. The same text
    /// as the turn's last post is that post, saved again if it was not yet.
    ///
    /// # Errors
    /// [`PostRecordError::NotLoaded`](super::super::PostRecordError::NotLoaded) before the conversation is loaded;
    /// [`PostRecordError::ShowsEverything`](super::super::PostRecordError::ShowsEverything) unless [`Self::show_only_posts`] was recorded;
    /// [`PostRecordError::UnknownTurn`](super::super::PostRecordError::UnknownTurn) for a turn it does not hold;
    /// [`PostRecordError::TooMany`](super::super::PostRecordError::TooMany) past what one turn may post;
    /// [`PostRecordError::Storage`](super::super::PostRecordError::Storage) when retained but not saved.
    pub async fn record_post(
        &self,
        turn: ExecutionId,
        text: super::super::PostText,
    ) -> Result<(), super::super::PostRecordError> {
        let mut evidence = self.evidence.lock().await;
        let snapshot = evidence
            .observed()
            .ok_or(super::super::PostRecordError::NotLoaded)?;
        if let Some(record) = super::super::posts::next(
            snapshot,
            evidence.invocation(&turn).map(|(_, record)| record),
            text,
        )? {
            evidence
                .record(vec![SessionChange::Post(record)])
                .map_err(super::super::PostRecordError::Storage)?;
        }
        self.save_observed(&mut evidence)
            .await
            .map_err(super::super::PostRecordError::Storage)
    }
}
