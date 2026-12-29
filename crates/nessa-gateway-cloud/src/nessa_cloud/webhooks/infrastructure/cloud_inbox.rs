use std::sync::Arc;

use async_trait::async_trait;
use nessa_account_sign_in::infrastructure::cloud::CloudCalls;
use nessa_cloud_client::{
    CallError, CallProblem, CloudRequest, Method, SignedInClient, SignedSocket, SocketClosed,
    Target,
};
use nessa_cloud_contract::{
    ConfirmWebhooksRequest, Hook, HookPage, InboxRing, MakeHookRequest, Refusal, WaitingWebhooks,
    WebhookContent,
};
use nessa_cloud_sealing::{from_text, open_webhook, SealingSecret, WebhookLock};

use crate::nessa_cloud::application::{CloudError, HeldConnections};
use crate::nessa_cloud::webhooks::application::{
    BellSilent, CloudInbox, HeldInbox, HeldInboxes, InboxBell, InboxProblem, MadeHook, NotOpened,
    RingAbout, Waiting, WaitingWebhook, WebhookRequest,
};
use crate::nessa_cloud::webhooks::domain::{HookId, InboxOwner, UnfinishedHook};

const MOST_IN_ONE_ANSWER: &str = "50";
const MOST_ANSWER_BYTES: usize = 24 * 1024 * 1024;
const MOST_ADDRESS_PAGES: usize = 20;
const MOST_RING_BYTES: usize = 4 * 1024;

pub struct ServiceInbox {
    client: SignedInClient,
    owner: InboxOwner,
    sealing: Arc<SealingSecret>,
}

impl ServiceInbox {
    pub fn new(client: SignedInClient, owner: InboxOwner, sealing: Arc<SealingSecret>) -> Self {
        Self {
            client,
            owner,
            sealing,
        }
    }
}

pub struct SignedInInboxes {
    pub connections: HeldConnections,
    pub calls: CloudCalls,
}

#[async_trait]
impl HeldInboxes for SignedInInboxes {
    async fn holds(&self) -> Result<Option<HeldInbox>, CloudError> {
        let Some(holding) = self.connections.holds().await? else {
            return Ok(None);
        };
        let session = holding.pass().session();
        let owner = InboxOwner {
            account: session.account.clone(),
            device: session.device.clone(),
        };
        let sealing = Arc::new(holding.keys().sealing.clone());
        let inbox = ServiceInbox::new(self.calls.of(&holding), owner.clone(), sealing);
        Ok(Some(HeldInbox {
            holding,
            owner,
            inbox: Arc::new(inbox),
        }))
    }
}

struct SocketBell(SignedSocket);

#[async_trait]
impl InboxBell for SocketBell {
    async fn rings(&mut self) -> Result<RingAbout, BellSilent> {
        let said = self.0.next().await.map_err(|closed| match closed {
            SocketClosed::SignInEnded => BellSilent::SignedOut,
            _ => BellSilent::Lost,
        })?;
        match serde_json::from_str::<InboxRing>(&said) {
            Ok(ring) if ring.kind == "ring" => Ok(match ring.about.as_deref() {
                None => RingAbout::Anything,
                Some("webhooks") => RingAbout::Webhooks,
                Some("invitations") => RingAbout::Invitations,
                Some(_) => RingAbout::Unknown,
            }),
            _ => Err(BellSilent::Lost),
        }
    }
}

fn target(path: &[&str]) -> Result<Target, InboxProblem> {
    let whole: Vec<&str> = std::iter::once("webhooks")
        .chain(path.iter().copied())
        .collect();
    Target::of(&whole).map_err(|_| InboxProblem::Refused)
}

fn problem_of(error: &CallError) -> InboxProblem {
    let may_be_done = error.applied() == nessa_cloud_client::Applied::Unknown;
    match error.problem() {
        CallProblem::Refused(_) if may_be_done => InboxProblem::Unconfirmed,
        CallProblem::Refused(refusal) => match refusal.as_ref() {
            Refusal::OverLimit { .. } => InboxProblem::LimitReached,
            Refusal::FeaturePaused { .. } => InboxProblem::Paused,
            Refusal::NotFound { .. } => InboxProblem::Gone,
            _ => InboxProblem::Refused,
        },
        CallProblem::SignInRequired => InboxProblem::SignedOut,
        CallProblem::SignInEnded => InboxProblem::Unconfirmed,
        CallProblem::CannotBeSent => InboxProblem::Refused,
        _ if !may_be_done => InboxProblem::Unreachable,
        _ => InboxProblem::Unconfirmed,
    }
}

#[async_trait]
impl CloudInbox for ServiceInbox {
    async fn take(&self, after: u64) -> Result<Waiting, InboxProblem> {
        let after = after.to_string();
        let target = Target::with_query(
            &["webhooks", "waiting"],
            &[("after", &after), ("limit", MOST_IN_ONE_ANSWER)],
        )
        .map_err(|_| InboxProblem::Refused)?;
        let asked = CloudRequest::get(target).answered_by_at_most(MOST_ANSWER_BYTES);
        let answer = self.client.send(&asked).await;
        let answer = answer.map_err(|error| problem_of(&error))?;
        let waiting: WaitingWebhooks =
            serde_json::from_slice(&answer).map_err(|_| InboxProblem::Unconfirmed)?;
        Ok(Waiting {
            inbox: waiting.inbox,
            last: waiting.last,
            lost_through: waiting.lost_through,
            webhooks: waiting
                .webhooks
                .into_iter()
                .map(|one| WaitingWebhook {
                    webhook: one.webhook,
                    order: one.order,
                    hook: one.hook,
                    received_at_ms: one.received_at_ms,
                    locked: one.locked,
                })
                .collect(),
        })
    }

    async fn confirm(&self, inbox: &str, through: u64) -> Result<(), InboxProblem> {
        let body = ConfirmWebhooksRequest {
            inbox: inbox.to_owned(),
            through,
        };
        let request = CloudRequest::json(Method::Post, target(&["confirm"])?, &body)
            .map_err(|_| InboxProblem::Refused)?;
        let sent = self.client.send(&request).await;
        sent.map(drop).map_err(|error| problem_of(&error))
    }

    async fn make_hook(&self, asked: &UnfinishedHook) -> Result<MadeHook, InboxProblem> {
        let body = MakeHookRequest {
            request_id: asked.request.clone(),
            name: asked.name.clone(),
        };
        let made = self
            .client
            .change::<_, Hook>(Method::Post, target(&["addresses"])?, &body)
            .await
            .map_err(|error| problem_of(&error))?;
        Ok(MadeHook {
            hook_id: HookId::new(made.hook).map_err(|_| InboxProblem::Unconfirmed)?,
            url: made.url,
        })
    }

    async fn addresses(&self) -> Result<Vec<HookId>, InboxProblem> {
        let mut found = Vec::new();
        let mut after: Option<String> = None;
        for _ in 0..MOST_ADDRESS_PAGES {
            let cursor = after.as_deref().map(|cursor| ("after", cursor));
            let query: Vec<(&str, &str)> = cursor.into_iter().collect();
            let target = Target::with_query(&["webhooks", "addresses"], &query)
                .map_err(|_| InboxProblem::Refused)?;
            let answer = self.client.send(&CloudRequest::get(target)).await;
            let answer = answer.map_err(|error| problem_of(&error))?;
            let page: HookPage =
                serde_json::from_slice(&answer).map_err(|_| InboxProblem::Unconfirmed)?;
            for one in page.items {
                found.push(HookId::new(one.hook).map_err(|_| InboxProblem::Unconfirmed)?);
            }
            after = page.next;
            if after.is_none() {
                return Ok(found);
            }
        }
        Err(InboxProblem::Unconfirmed)
    }

    async fn remove_hook(&self, hook_id: &HookId) -> Result<(), InboxProblem> {
        let target = target(&["addresses", hook_id.as_str(), "remove"])?;
        let request = CloudRequest::without_body(Method::Post, target);
        let sent = self.client.send(&request).await;
        sent.map(drop).map_err(|error| match error.problem() {
            CallProblem::Refused(refusal) if matches!(**refusal, Refusal::NotFound { .. }) => {
                InboxProblem::Gone
            }
            _ => problem_of(&error),
        })
    }

    async fn bell(&self) -> Result<Box<dyn InboxBell>, InboxProblem> {
        let opened = self
            .client
            .open_socket(target(&["socket"])?, MOST_RING_BYTES)
            .await;
        match opened {
            Ok(socket) => Ok(Box::new(SocketBell(socket))),
            Err(error) => Err(problem_of(&error)),
        }
    }

    fn new_request(&self) -> Result<String, InboxProblem> {
        let id = self.client.cloud().request_id();
        id.map(|id| id.as_str().to_owned())
            .map_err(|_| InboxProblem::Refused)
    }

    fn open(&self, webhook: &WaitingWebhook) -> Result<WebhookRequest, NotOpened> {
        let lock = WebhookLock {
            account: &self.owner.account,
            device: &self.owner.device,
            hook: &webhook.hook,
            webhook: &webhook.webhook,
            received_at_ms: webhook.received_at_ms,
        };
        let content =
            open_webhook(&self.sealing, lock, &webhook.locked).map_err(|_| NotOpened::Locked)?;
        read_content(&content).ok_or(NotOpened::Unreadable)
    }
}

fn read_content(content: &[u8]) -> Option<WebhookRequest> {
    let content: WebhookContent = serde_json::from_slice(content).ok()?;
    let headers = content.headers.into_iter();
    let headers = headers.map(|header| Some((header.name, from_text(&header.value).ok()?)));
    Some(WebhookRequest {
        headers: headers.collect::<Option<_>>()?,
        body: from_text(&content.body).ok()?,
    })
}
