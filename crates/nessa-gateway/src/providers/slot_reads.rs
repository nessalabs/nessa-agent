use super::mcp::{Client, Failure};
use super::slots::{SlotError, SlotName, SlotPage};
use nessa_auth::{application::ports::Clock, application::session::AuthenticatedSession};
use serde_json::{json, Value};
use std::future::Future;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SlotKey {
    pub scope: String,
    pub handle: String,
    pub version: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Offered {
    pub pages: Vec<(String, String)>,
}

impl Offered {
    pub(crate) fn uri(&self, slot: SlotName) -> Option<&str> {
        self.pages
            .iter()
            .find_map(|(name, uri)| (name == slot.as_str()).then_some(uri.as_str()))
    }
}

pub(crate) enum SlotJob {
    Offers {
        scope: String,
        answer: Option<Result<Offered, SlotError>>,
    },
    Page(Box<PageJob>),
}

pub(crate) struct PageJob {
    pub key: SlotKey,
    pub slot: SlotName,
    pub answer: Option<Result<Option<SlotPage>, SlotError>>,
}

pub(crate) async fn exchange(client: &Client, job: &mut SlotJob) {
    match job {
        SlotJob::Offers { scope, answer } => *answer = Some(offers(client, scope).await),
        SlotJob::Page(job) => job.answer = Some(page(client, &job.key, job.slot).await),
    }
}

fn ended(failure: Failure) -> SlotError {
    match failure {
        Failure::Revoked | Failure::Gone => SlotError::Revoked,
        _ => SlotError::Unavailable,
    }
}

async fn offers(client: &Client, scope: &str) -> Result<Offered, SlotError> {
    let caps = client.open_scope(scope).await.map_err(ended)?;
    if !caps.iter().any(|cap| cap == "read") {
        return Err(SlotError::Unavailable);
    }
    let described = client
        .call("provider_describe", json!({}))
        .await
        .map_err(ended)?;
    if described["classification"] != "shareable" {
        return Ok(Offered::default());
    }
    let pages = described["slots"]
        .as_array()
        .map(|slots| {
            slots
                .iter()
                .filter_map(|slot| {
                    Some((
                        slot["slot"].as_str()?.to_owned(),
                        slot["uri"].as_str()?.to_owned(),
                    ))
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(Offered { pages })
}

async fn visible(client: &Client, arguments: &Value) -> Result<bool, SlotError> {
    match client.call("provider_visible", arguments.clone()).await {
        Ok(answer) if answer["classification"] == "shareable" => Ok(true),
        Ok(_) => Err(SlotError::Revoked),
        Err(Failure::Conflict) => Ok(false),
        Err(failure) => Err(ended(failure)),
    }
}

async fn page(
    client: &Client,
    key: &SlotKey,
    slot: SlotName,
) -> Result<Option<SlotPage>, SlotError> {
    let offered = offers(client, &key.scope).await?;
    let Some(uri) = offered.uri(slot) else {
        return Ok(None);
    };
    let arguments = json!({ "scope": key.scope, "handle": key.handle, "version": key.version });
    if !visible(client, &arguments).await? {
        return Ok(None);
    }
    let read = match client.call("provider_read", arguments).await {
        Ok(read) => read,
        Err(Failure::Conflict) => return Ok(None),
        Err(failure) => return Err(ended(failure)),
    };
    if read["classification"] != "shareable" {
        return Err(SlotError::Revoked);
    }
    if read["content"]["kind"] != "issue" {
        return Ok(None);
    }
    let Some(resource) = client.read_page(uri).await else {
        return Err(SlotError::Unavailable);
    };
    Ok(Some(SlotPage {
        content: read["content"].clone(),
        native: read["native"].clone(),
        ..resource
    }))
}

impl SlotJob {
    pub(crate) fn settle(&mut self, readable: bool) {
        match self {
            Self::Offers { answer, .. } => trusted(answer, readable),
            Self::Page(job) => trusted(&mut job.answer, readable),
        }
    }
}

fn trusted<T>(answer: &mut Option<Result<T, SlotError>>, readable: bool) {
    let ended = matches!(answer, Some(Err(SlotError::Revoked)));
    if answer.is_none() || !(readable || ended) {
        *answer = Some(Err(SlotError::Unavailable));
    }
}

impl super::Probe {
    pub(crate) async fn slot_read(
        &self,
        session: &AuthenticatedSession,
        clock: &dyn Clock,
        launch: impl Future<Output = Option<AuthenticatedSession>>,
        cleanup: impl Future<Output = Option<AuthenticatedSession>>,
        job: SlotJob,
    ) -> Option<SlotJob> {
        let mut job = super::board::Job::Slot(Box::new(job));
        let ran = self
            .run(session, clock, launch, cleanup, &mut job, None)
            .await;
        let super::board::Job::Slot(mut slot) = job else {
            return None;
        };
        slot.settle(matches!(ran, Ok(Some(_))));
        Some(*slot)
    }
}
