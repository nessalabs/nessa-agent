use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth_ports::{
    application::authorization::AuthorizeAction, application::ports::AccessReader,
    application::ports::Clock, application::ports::Decision, application::ports::PolicyEvaluator,
    application::ports::SessionEvidence, application::session::ResumeSession, domain::Action,
    domain::AudienceId, domain::Resource,
};
use nessa_cloud_contract::{PageKind, PageOptions, PageReach, PageStanding, ReachedLimit};
use nessa_publish::{
    application::{
        AuditRecord, Caller, CardAnswer, Offer, Outcome, PageAct, PageView, Pages, Publish,
        PublishFirst, Shown, Want,
    },
    domain::{is_name, is_note, public_address, Access, PageProblem},
};
use nessa_session_view::view::{
    ConversationPublishAccess, ConversationPublishAsk, ConversationPublishKind,
};
use tokio::sync::watch;
use url::Url;

use nessa_conversation::application::{
    AgentPages, AgentPublish, AgentPublished, ConversationCaller, NotPublished, PageAccessAsk,
    ReadyToPublish, ReviewAnswerer,
};

use crate::nessa_cloud::infrastructure::KnownCredential;

const PUBLISH: &str = "pages.publish";

pub struct Approvers {
    pub audience: AudienceId,
    pub gateway: Resource,
    pub access: Arc<dyn AccessReader>,
    pub policy: Arc<dyn PolicyEvaluator>,
    pub clock: Arc<dyn Clock>,
}

impl Approvers {
    async fn may_publish(
        &self,
        asking: &ConversationCaller,
        approved: &ReviewAnswerer,
    ) -> Result<bool, PageProblem> {
        let unavailable = |_| PageProblem::StorageUnavailable;
        let evidence = SessionEvidence::new(approved.surface_id.as_bytes().to_vec())
            .map_err(|_| PageProblem::NotAllowed)?;
        let resumed = ResumeSession {
            policy: self.policy.as_ref(),
            verifier: &KnownCredential {
                expected_audience: self.audience.clone(),
            },
            access: self.access.as_ref(),
            clock: self.clock.as_ref(),
        }
        .execute(&evidence, &self.audience)
        .await;
        let session = match resumed {
            Ok((session, _)) => session,
            Err(error) if error.is_momentary() => return Err(PageProblem::StorageUnavailable),
            Err(_) => return Ok(false),
        };
        if session.context().principal_id() != &approved.principal_id
            || session.context().organization_id() != &asking.organization_id
        {
            return Ok(false);
        }
        let decision = AuthorizeAction {
            access: self.access.as_ref(),
            clock: self.clock.as_ref(),
            policy: self.policy.as_ref(),
        }
        .execute(
            &session,
            &Action::new(PUBLISH).map_err(|_| PageProblem::NotAllowed)?,
            &self.gateway,
        )
        .await
        .map_err(unavailable)?;
        Ok(matches!(decision, Decision::Allow))
    }
}

pub struct PagesForAgents {
    pages: Arc<Pages>,
    approvers: Approvers,
    pages_url: Url,
}

impl PagesForAgents {
    pub fn new(pages: Arc<Pages>, approvers: Approvers, pages_url: Url) -> Self {
        Self {
            pages,
            approvers,
            pages_url,
        }
    }

    async fn note(
        &self,
        asking: &ConversationCaller,
        agent: &str,
        ready: &ReadyToPublish,
        by: Option<&ReviewAnswerer>,
        outcome: Outcome,
    ) -> Result<(), PageProblem> {
        let (principal, credential) = match by {
            Some(by) => (by.principal_id.as_str(), by.surface_id.as_str()),
            None => (asking.answerer().as_str(), asking.surface_id.as_str()),
        };
        self.pages
            .note(&AuditRecord {
                operation: asking.action_id.clone(),
                account: ready.account.clone(),
                caller: caller(asking, principal, credential, agent),
                page: ready.shown.page_id.clone(),
                decided_on: ready.change,
                found: None,
                act: PageAct::Publish {
                    artifact: ready.shown.artifact_id.clone(),
                    version: ready.shown.version,
                    access: Some(match ready.shown.access {
                        ConversationPublishAccess::Public => PageReach::Public,
                        ConversationPublishAccess::Link => PageReach::Link,
                        ConversationPublishAccess::Private => PageReach::Private,
                    }),
                    opened: match wanted(ready) {
                        Ok(Want::First(first)) => Some(first.opened()),
                        _ => None,
                    },
                },
                outcome,
            })
            .await
    }

    fn first(
        &self,
        publish: AgentPublish,
        version: u32,
        offer: Offer,
    ) -> Result<ReadyToPublish, String> {
        let access = publish.access.ok_or("access_needed")?;
        let (access, name, url) = match (access, publish.name) {
            (PageAccessAsk::Private, None) => (ConversationPublishAccess::Private, None, None),
            (PageAccessAsk::Public, Some(name)) if is_name(&name) => {
                let held = offer.page.as_ref().filter(|page| {
                    page.page.reach == PageReach::Public
                        && page.record.as_ref().and_then(|record| record.name.as_ref())
                            == Some(&name)
                });
                let url = match held {
                    Some(page) => page.url.clone(),
                    None => {
                        let unknown = match offer.needs_username {
                            true => PageProblem::UsernameNeeded,
                            false => PageProblem::Unavailable,
                        };
                        let username = offer.username.as_deref().ok_or(unknown.cause())?;
                        public_address(&self.pages_url, &name, username)
                            .ok_or(PageProblem::InvalidRequest.cause())?
                    }
                };
                let url = Some(url);
                (ConversationPublishAccess::Public, Some(name), url)
            }
            _ => return Err("invalid_request".to_owned()),
        };
        Ok(ReadyToPublish {
            account: offer.account,
            shown: ConversationPublishAsk {
                artifact_id: publish.artifact.to_string(),
                version,
                title: offer.title,
                kind: shown_kind(offer.kind),
                access,
                name,
                together: publish.together.unwrap_or(false),
                page_id: None,
                url,
                taken_down: false,
                note: publish.note,
            },
            change: None,
        })
    }
}

fn shown_kind(kind: PageKind) -> ConversationPublishKind {
    match kind {
        PageKind::App => ConversationPublishKind::App,
        PageKind::Doc => ConversationPublishKind::Doc,
    }
}

fn caller(caller: &ConversationCaller, principal: &str, credential: &str, agent: &str) -> Caller {
    Caller {
        organization: caller.organization_id.as_str().to_owned(),
        principal: principal.to_owned(),
        credential: credential.to_owned(),
        agent: Some(agent.to_owned()),
    }
}

fn answered(how: CardAnswer, by: Option<&ReviewAnswerer>) -> Outcome {
    Outcome::Answered {
        how,
        answer: by.map(|by| by.request_id.clone()),
    }
}

fn address_to_give(page: &PageView) -> Option<String> {
    (page.page.reach != PageReach::Link).then(|| page.url.clone())
}

fn cause(problem: PageProblem) -> String {
    match problem {
        PageProblem::LimitReached(Some(limit)) => told(problem.cause(), &limit),
        problem => problem.cause().to_owned(),
    }
}

fn told(cause: &str, limit: &ReachedLimit) -> String {
    let mut words = cause.to_owned();
    if let Ok(serde_json::Value::String(name)) = serde_json::to_value(limit.limit) {
        words.push_str(": ");
        words.push_str(&name);
    }
    if limit.tier_helps {
        words.push_str(", a higher plan allows more");
    }
    if limit.resets_at_ms.is_some() {
        words.push_str(", waiting helps");
    }
    words
}

fn wanted(ready: &ReadyToPublish) -> Result<Want, String> {
    let shown = &ready.shown;
    match (&shown.page_id, ready.change) {
        (Some(page), Some(change)) => Ok(Want::Again {
            page: page.clone(),
            change,
        }),
        (None, None) => Ok(Want::First(PublishFirst {
            access: match (shown.access, &shown.name) {
                (ConversationPublishAccess::Private, _) => Access::Private,
                (ConversationPublishAccess::Link, _) => Access::Link,
                (ConversationPublishAccess::Public, Some(name)) => {
                    Access::Public { name: name.clone() }
                }
                (ConversationPublishAccess::Public, None) => {
                    return Err("invalid_request".to_owned())
                }
            },
            options: PageOptions {
                copies: false,
                searchable: false,
            },
            together: shown.together,
            anyone: None,
        })),
        _ => Err("invalid_request".to_owned()),
    }
}

#[async_trait]
impl AgentPages for PagesForAgents {
    async fn prepare(
        &self,
        asking: &ConversationCaller,
        publish: AgentPublish,
        version: u32,
    ) -> Result<ReadyToPublish, String> {
        if !publish.note.as_deref().is_none_or(is_note) {
            return Err("invalid_request".to_owned());
        }
        let reader = caller(
            asking,
            asking.answerer().as_str(),
            &asking.surface_id,
            "asking",
        );
        let offer = self
            .pages
            .offer(&reader, &publish.artifact.to_string(), version)
            .await
            .map_err(cause)?;
        let page = match &offer.page {
            Some(page) if !offer.first => page.clone(),
            _ => return self.first(publish, version, offer),
        };
        if publish.access.is_some() || publish.name.is_some() || publish.together.is_some() {
            return Err("access_is_the_persons".to_owned());
        }
        Ok(ReadyToPublish {
            account: offer.account,
            shown: ConversationPublishAsk {
                artifact_id: publish.artifact.to_string(),
                version,
                title: offer.title,
                kind: shown_kind(offer.kind),
                access: match page.page.reach {
                    PageReach::Public => ConversationPublishAccess::Public,
                    PageReach::Link => ConversationPublishAccess::Link,
                    PageReach::Private => ConversationPublishAccess::Private,
                },
                name: None,
                together: page.live.as_ref().is_some_and(|live| live.together),
                url: address_to_give(&page),
                taken_down: matches!(page.page.standing, PageStanding::TakenDown { .. }),
                page_id: Some(page.page.page),
                note: publish.note,
            },
            change: Some(page.page.revision),
        })
    }

    async fn asked(
        &self,
        asking: &ConversationCaller,
        agent: &str,
        ready: &ReadyToPublish,
    ) -> Result<(), String> {
        self.note(asking, agent, ready, None, Outcome::Asked)
            .await
            .map_err(cause)
    }

    async fn not_published(
        &self,
        asking: &ConversationCaller,
        agent: &str,
        ready: &ReadyToPublish,
        why: &NotPublished,
    ) {
        let (by, how) = match why {
            NotPublished::Declined(by) => (Some(by), CardAnswer::Declined),
            NotPublished::Nobody => (None, CardAnswer::Nobody),
            NotPublished::TurnEnded(by) => (by.as_ref(), CardAnswer::TurnEnded),
            NotPublished::NotShown => (None, CardAnswer::NotShown),
        };
        let answered = answered(how, by);
        if self.note(asking, agent, ready, by, answered).await.is_err() {
            tracing::error!("the end of an agent's question about publishing was not recorded");
        }
    }

    async fn publish(
        &self,
        asking: &ConversationCaller,
        agent: &str,
        ready: &ReadyToPublish,
        approved: &ReviewAnswerer,
        stop: watch::Receiver<bool>,
    ) -> Result<AgentPublished, String> {
        let may = self.approvers.may_publish(asking, approved).await;
        let how = match may {
            Ok(true) => CardAnswer::Allowed,
            Ok(false) => CardAnswer::MayNot,
            Err(_) => CardAnswer::Unchecked,
        };
        self.note(
            asking,
            agent,
            ready,
            Some(approved),
            answered(how, Some(approved)),
        )
        .await
        .map_err(cause)?;
        if !may.map_err(cause)? {
            return Err(cause(PageProblem::NotAllowed));
        }
        let publish = Publish {
            request: asking.action_id.clone(),
            artifact: ready.shown.artifact_id.clone(),
            version: ready.shown.version,
            note: ready.shown.note.clone(),
            want: wanted(ready)?,
            shown: Some(Shown {
                account: ready.account.clone(),
                url: ready.shown.url.clone().filter(|_| ready.change.is_none()),
                stop,
            }),
        };
        let person = caller(
            asking,
            approved.principal_id.as_str(),
            &approved.surface_id,
            agent,
        );
        let view = self.pages.publish(&person, &publish).await.map_err(cause)?;
        Ok(AgentPublished {
            url: address_to_give(&view),
            page: view.page.page,
            version: publish.version,
        })
    }
}
