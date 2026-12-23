use super::delivery::{Deadline, Outgoing};
use super::target::{
    backoff, by_reply, code_of, retry_after, Run, Sent, Target, DELIVERY_TIMEOUT, LIST_REREAD_FLOOR,
};
use crate::conversation::application::{
    ArtifactIndexEntry, ConversationError, ConversationService,
};
use crate::product::{
    artifacts::own_session,
    conversation::caller,
    refusals::nothing_done,
    socket::{admit_now, success},
    state::ProductRouteState,
};
use crate::timer::clock;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_protocol::product::generated::{
    product_event, product_method, ArtifactChangeKind, ArtifactChanged, ArtifactSubscribeResult,
    ConversationSubscriptionEndReason,
};
use nessa_protocol::product_contract::generated::ConversationErrorCode;
use nessa_sdk::application::agent_execution::sessions::ArtifactId;
use std::{collections::HashMap, sync::Arc};
use tokio::sync::OwnedSemaphorePermit;

pub(super) fn changes(
    conversation: &str,
    before: &[ArtifactIndexEntry],
    now: &[ArtifactIndexEntry],
) -> Vec<ArtifactChanged> {
    let earlier: HashMap<_, _> = before.iter().map(|entry| (entry.artifact, entry)).collect();
    let current: HashMap<_, _> = now.iter().map(|entry| (entry.artifact, entry)).collect();
    let changed = now.iter().flat_map(|entry| {
        kinds(earlier.get(&entry.artifact).copied(), entry)
            .into_iter()
            .map(|kind| changed(Some(conversation), kind, entry))
    });
    let gone = before
        .iter()
        .filter(|entry| !current.contains_key(&entry.artifact))
        .map(|entry| ArtifactChanged {
            conversation_id: Some(conversation.to_owned()),
            artifact_id: entry.artifact.to_string(),
            kind: ArtifactChangeKind::Unpublished,
            version: None,
            change: entry.change.saturating_add(1),
        });
    changed.chain(gone).collect()
}

fn changed(
    conversation: Option<&str>,
    kind: ArtifactChangeKind,
    entry: &ArtifactIndexEntry,
) -> ArtifactChanged {
    ArtifactChanged {
        conversation_id: conversation.map(str::to_owned),
        artifact_id: entry.artifact.to_string(),
        kind,
        version: Some(u64::from(entry.version)),
        change: entry.change,
    }
}

fn kinds(was: Option<&ArtifactIndexEntry>, now: &ArtifactIndexEntry) -> Vec<ArtifactChangeKind> {
    let Some(was) = was else {
        return vec![ArtifactChangeKind::Version];
    };
    if now.change <= was.change {
        return Vec::new();
    }
    let versions = u64::from(now.version.saturating_sub(was.version));
    let renamed = now.name != was.name;
    let moved = now.place != was.place;
    let told = versions + u64::from(renamed) + u64::from(moved);
    [
        (versions > 0, ArtifactChangeKind::Version),
        (renamed, ArtifactChangeKind::Renamed),
        (moved, ArtifactChangeKind::Moved),
        (now.change - was.change > told, ArtifactChangeKind::Comments),
    ]
    .into_iter()
    .filter_map(|(so, kind)| so.then_some(kind))
    .collect()
}

struct Follower<'a> {
    state: &'a ProductRouteState,
    service: &'a ConversationService,
    session: &'a AuthenticatedSession,
    request: &'a str,
    artifact: ArtifactId,
}

impl Follower<'_> {
    async fn read(&self) -> Result<ArtifactIndexEntry, String> {
        let mut attempt = 0;
        loop {
            let permit = self
                .state
                .admission
                .requests()
                .clone()
                .acquire_owned()
                .await;
            let (wait, code) = match self.admitted().await {
                Err(code) => {
                    let transient = code == ConversationErrorCode::TemporarilyUnavailable.as_str();
                    (backoff(transient, attempt), code.to_owned())
                }
                Ok(session) => match self.newest(&session).await {
                    Ok(entry) => return Ok(entry),
                    Err(error) => (retry_after(&error, attempt), code_of(&error)),
                },
            };
            drop(permit);
            clock::sleep(wait.ok_or(code)?).await;
            attempt += 1;
        }
    }

    async fn admitted(&self) -> Result<AuthenticatedSession, &'static str> {
        let method = product_method::ARTIFACT_SUBSCRIBE;
        let session = admit_now(self.state, self.session, method).await?;
        own_session(self.state, &session).await?;
        Ok(session)
    }

    async fn newest(
        &self,
        session: &AuthenticatedSession,
    ) -> Result<ArtifactIndexEntry, ConversationError> {
        self.service
            .readable_artifact(&caller(session, self.request.to_owned()), self.artifact)
            .await
            .map(ArtifactIndexEntry::from)
    }
}

pub(super) async fn run(run: Run) {
    let Run {
        state,
        service,
        session,
        id,
        request,
        target,
        deliveries,
        slot,
        read_by,
        reply_by,
        ..
    } = run;
    let refuse = |code: &str, slot: Arc<OwnedSemaphorePermit>| {
        drop(deliveries.offer(
            &id,
            Outgoing::Reply(nothing_done(&request, code)),
            Deadline::Last(clock::now() + DELIVERY_TIMEOUT),
            Some(slot),
        ));
    };
    let (Target::Artifact(artifact), Some(service)) = (target, service) else {
        return;
    };
    let Some(store) = service.artifact_store() else {
        return refuse(&code_of(&ConversationError::Unavailable), slot);
    };
    let mut wake = store.changes();
    let follower = Follower {
        state: &state,
        service: &service,
        session: &session,
        request: &request,
        artifact,
    };
    let mut told = match by_reply(read_by, follower.read()).await {
        Ok(entry) => entry,
        Err(code) => return refuse(&code, slot),
    };
    let answer = ArtifactSubscribeResult {
        subscription_id: id.clone(),
        artifact_id: artifact.to_string(),
        change: told.change,
    };
    let answered = deliveries.offer(
        &id,
        Outgoing::Reply(success(&request, &answer)),
        Deadline::Reply(reply_by),
        Some(slot),
    );
    if answered.await.is_err() {
        return;
    }
    let mut sent = Sent::new(deliveries.clone(), id.clone(), None);
    loop {
        if wake.changed().await.is_err() {
            return sent.end(ConversationSubscriptionEndReason::SourceClosed, None);
        }
        clock::sleep(LIST_REREAD_FLOOR).await;
        wake.mark_unchanged();
        let now = match follower.read().await {
            Ok(now) => now,
            Err(code) => {
                return sent.end(ConversationSubscriptionEndReason::Refused, Some(code));
            }
        };
        for kind in kinds(Some(&told), &now) {
            let payload = serde_json::to_value(changed(None, kind, &now))
                .expect("generated payload serializes");
            if !sent.write(product_event::ARTIFACT_CHANGED, payload).await {
                return;
            }
        }
        told = now;
    }
}

#[cfg(test)]
#[path = "../../../tests/product/subscription/artifacts.rs"]
mod tests;
