use crate::application::{
    Answer, JoinedPeople, LiveService, NewContent, NotKnown, PagePeople, RoomLine, ServiceProblem,
};
use async_trait::async_trait;
use nessa_account_key::application::{Holding, SignedIn};
use nessa_account_key::infrastructure::cloud::CloudCalls;
use nessa_cloud_client::{
    CallError, CallProblem, CloudRequest, Method, RequestProblem, SignedSocket, Target,
};
use nessa_cloud_contract::{
    LiveMessage, LiveMessageRequest, LivePage, MemberPage, MemberState, PageRole,
    ReplaceContentRequest, ReplacedContent, RoomKeyRequest, UploadedContent,
};
use nessa_telemetry::Run;
use serde::{de::DeserializeOwned, Serialize};
use std::future::Future;
use std::pin::pin;
use std::sync::Arc;
use tokio::sync::mpsc;

const MOST_ANSWER_BYTES: usize = 256 * 1024;
pub(super) const MOST_CONTENT_BYTES: usize = 64 * 1024 * 1024;
const MOST_MESSAGE_BYTES: usize = 8 * 1024 * 1024;
const WAITING_TO_SEND: usize = 64;
const WAITING_TO_BE_HEARD: usize = 256;
const MOST_PEOPLE_PAGES: usize = 1_000;

pub struct CloudLive {
    calls: CloudCalls,
    signed_in: Arc<SignedIn>,
}

fn malformed<Problem>(_: Problem) -> ServiceProblem {
    ServiceProblem::Malformed
}

fn target(path: &[&str], after: Option<&str>) -> Answer<Target> {
    let whole = [&["live"], path].concat();
    let query: Vec<_> = after.map(|after| ("after", after)).into_iter().collect();
    Target::with_query(&whole, &query).map_err(malformed::<RequestProblem>)
}

fn problem(error: CallError) -> ServiceProblem {
    match error.into_problem() {
        CallProblem::Refused(refusal) => ServiceProblem::Refused(refusal),
        CallProblem::SignInRequired | CallProblem::SignInEnded => ServiceProblem::SignInRequired,
        CallProblem::RefusedWithUnknownCode(_)
        | CallProblem::AnswerNotUnderstood
        | CallProblem::AnswerTooLarge
        | CallProblem::CannotBeSent => ServiceProblem::Malformed,
        _ => ServiceProblem::Unavailable,
    }
}

fn read<Out: DeserializeOwned>(bytes: &[u8]) -> Answer<Out> {
    serde_json::from_slice(bytes).map_err(malformed)
}

impl CloudLive {
    #[must_use]
    pub fn new(calls: CloudCalls, signed_in: Arc<SignedIn>) -> Self {
        Self { calls, signed_in }
    }

    async fn holds(&self) -> Answer<Arc<Holding>> {
        let pass = self.signed_in.pass().await.ok().flatten();
        let holding = pass.and_then(|pass| pass.holds().ok());
        holding.ok_or(ServiceProblem::SignInRequired)
    }

    async fn send(&self, request: &CloudRequest) -> Answer<Vec<u8>> {
        let holding = self.holds().await?;
        let client = self.calls.of(&holding);
        client.send(request).await.map_err(problem)
    }

    async fn asks<Out: DeserializeOwned>(&self, request: CloudRequest) -> Answer<Out> {
        read(
            &self
                .send(&request.answered_by_at_most(MOST_ANSWER_BYTES))
                .await?,
        )
    }

    async fn post<Out: DeserializeOwned>(
        &self,
        path: &[&str],
        body: &(impl Serialize + Sync),
    ) -> Answer<Out> {
        let request = CloudRequest::json(Method::Post, target(path, None)?, body);
        self.asks(request.map_err(malformed)?).await
    }
}

#[async_trait]
impl PagePeople for CloudLive {
    async fn joined(&self, page: &str) -> Result<JoinedPeople, NotKnown> {
        let mut found = JoinedPeople::default();
        let mut after: Option<String> = None;
        for _ in 0..MOST_PEOPLE_PAGES {
            let path = ["pages", page, "people"];
            let asked = target(&path, after.as_deref()).map_err(|_| NotKnown)?;
            let answered = self.asks(CloudRequest::get(asked)).await;
            let people: MemberPage = answered.map_err(|_| NotKnown)?;
            for member in people.items {
                match (member.role, member.state, member.account) {
                    (PageRole::Owner, _, owner) => found.owner = owner,
                    (_, MemberState::Joined, Some(account)) => {
                        found.accounts.insert(account);
                    }
                    (_, MemberState::Joined, None) => return Err(NotKnown),
                    (_, MemberState::Invited, _) => found.still_invited += 1,
                }
            }
            if people.next.is_none() {
                return Ok(found);
            }
            if people.next == after {
                break;
            }
            after = people.next;
        }
        Err(NotKnown)
    }
}

#[async_trait]
impl LiveService for CloudLive {
    async fn page(&self, page: &str) -> Answer<LivePage> {
        let asked = target(&["pages", page], None)?;
        self.asks(CloudRequest::get(asked)).await
    }

    async fn set_key(&self, room: &str, request: &RoomKeyRequest) -> Answer<LivePage> {
        self.post(&["rooms", room, "key"], request).await
    }

    async fn upload(&self, room: &str, digest: &str, bytes: Vec<u8>) -> Answer<UploadedContent> {
        let path = ["rooms", room, "content", digest];
        self.asks(CloudRequest::put_bytes(target(&path, None)?, bytes))
            .await
    }

    async fn read(&self, room: &str, content: &UploadedContent) -> Answer<Vec<u8>> {
        let most = usize::try_from(content.bytes).map_err(malformed)?;
        if most > MOST_CONTENT_BYTES {
            return Err(ServiceProblem::Malformed);
        }
        let path = ["rooms", room, "content", &content.digest];
        let request = CloudRequest::get(target(&path, None)?);
        self.send(&request.answered_by_at_most(most.max(1))).await
    }

    async fn replace(&self, room: &str, content: &NewContent) -> Answer<LivePage> {
        let request = ReplaceContentRequest {
            request_id: content.request.clone(),
            revision: content.revision,
            content: content.content.clone(),
            key: content.key.clone(),
            through: content.through,
        };
        let replaced: ReplacedContent = self.post(&["rooms", room, "replace"], &request).await?;
        Ok(replaced.page)
    }

    async fn connect(&self, room: &str) -> Answer<RoomLine> {
        let holding = self.holds().await?;
        let socket = target(&["rooms", room, "socket"], None)?;
        let client = self.calls.of(&holding);
        let opened = client.open_socket(socket, MOST_MESSAGE_BYTES).await;
        let socket = opened.map_err(problem)?;
        let (send, to_send) = mpsc::channel(WAITING_TO_SEND);
        let (heard, receive) = mpsc::channel(WAITING_TO_BE_HEARD);
        let pass = holding.pass().clone();
        let running = async move { carries(socket, to_send, heard, pass.leaves()).await };
        tokio::spawn(Run::here().carry(running));
        Ok(RoomLine { send, receive })
    }
}

async fn carries(
    mut socket: SignedSocket,
    mut to_send: mpsc::Receiver<LiveMessageRequest>,
    heard: mpsc::Sender<LiveMessage>,
    leaves: impl Future<Output = ()>,
) {
    let mut leaves = pin!(leaves);
    let mut waiting: Option<LiveMessage> = None;
    loop {
        tokio::select! {
            () = &mut leaves => break,
            message = to_send.recv() => {
                let text = message.and_then(|message| serde_json::to_string(&message).ok());
                let Some(text) = text else {
                    break;
                };
                if socket.send(text).await.is_err() {
                    break;
                }
            }
            room = heard.reserve(), if waiting.is_some() => {
                let (Ok(room), Some(message)) = (room, waiting.take()) else {
                    break;
                };
                room.send(message);
            }
            arrived = socket.next(), if waiting.is_none() => {
                let Ok(text) = arrived else {
                    return;
                };
                waiting = serde_json::from_str(&text)
                    .inspect_err(|problem| {
                        tracing::warn!(%problem, "the live service sent a message that can't be read");
                    })
                    .ok();
                if waiting.is_none() {
                    break;
                }
            }
        }
    }
    socket.close().await;
}
