use std::sync::Arc;

use async_trait::async_trait;
use nessa_cloud_client::{Applied, CallError, CallProblem, CloudRequest, SignedCalls};
use nessa_cloud_contract::{self as contract, Refusal, RemovedMember, Route};
use serde::{de::DeserializeOwned, Serialize};
use url::Url;

use super::service::{Served, StandInPages};
use crate::domain::PagesProblem;
use crate::infrastructure::{OneSignIn, PageSignIns};

#[derive(Clone)]
pub struct StandInWire {
    pages: Arc<StandInPages>,
}

impl StandInWire {
    #[must_use]
    pub fn new(pages: Arc<StandInPages>) -> Self {
        Self { pages }
    }
}

fn message() -> String {
    "Shown in logs only".into()
}

fn refused(problem: PagesProblem) -> CallProblem {
    let message = message();
    let refusal = match problem {
        PagesProblem::NotConnected => return CallProblem::SignInRequired,
        PagesProblem::Unavailable | PagesProblem::Unconfirmed => return CallProblem::Unavailable,
        PagesProblem::Changed => Refusal::Changed {
            message,
            current: 9,
        },
        PagesProblem::DraftChanged { current } => Refusal::DraftChanged {
            message,
            current: current.map(|draft| *draft),
        },
        PagesProblem::AlreadyInvited => Refusal::AlreadyInvited {
            message,
            member: "member_00000000000000000000000000000001".into(),
        },
        PagesProblem::NotFound => Refusal::NotFound { message },
        PagesProblem::ReleaseGone => Refusal::ReleaseGone { message },
        PagesProblem::Forbidden => Refusal::Forbidden { message },
        PagesProblem::RequestReused => Refusal::RequestReused { message },
        PagesProblem::CopiesOff => Refusal::CopiesOff { message },
        PagesProblem::PageStopped => Refusal::PageStopped { message },
        PagesProblem::CursorExpired => Refusal::CursorExpired { message },
        PagesProblem::Locked
        | PagesProblem::Malformed
        | PagesProblem::Paused
        | PagesProblem::LimitReached
        | PagesProblem::Refused => Refusal::InvalidRequest {
            message,
            field: None,
        },
    };
    CallProblem::Refused(Box::new(refusal))
}

type Answered = Result<Vec<u8>, CallError>;

fn on_wire<Out>(served: Served<Out>, body: impl FnOnce(Out) -> Vec<u8>) -> Answered {
    match served {
        Served::NotSent => Err(CallError::new(CallProblem::NotReached, Applied::No)),
        Served::NoAnswer => Err(CallError::new(CallProblem::NoAnswer, Applied::Unknown)),
        Served::Garbage => Ok(b"<html>".to_vec()),
        Served::Answered(Ok(answer)) => Ok(body(answer)),
        Served::Answered(Err(problem)) => {
            let problem = refused(problem);
            let applied = match problem {
                CallProblem::Unavailable => Applied::Unknown,
                _ => Applied::No,
            };
            Err(CallError::new(problem, applied))
        }
    }
}

fn cannot_be_sent() -> CallError {
    CallError::new(CallProblem::CannotBeSent, Applied::No)
}

fn text(value: &impl Serialize) -> Vec<u8> {
    serde_json::to_vec(value).unwrap_or_default()
}

fn json<Out: Serialize>(served: Served<Out>) -> Answered {
    on_wire(served, |answer| text(&answer))
}

fn parts(route: Route, path: &str) -> Option<Vec<String>> {
    let named: Vec<&str> = route.path.split('/').collect();
    let given: Vec<&str> = path.split('/').collect();
    if named.len() != given.len() {
        return None;
    }
    let mut found = Vec::new();
    for (name, value) in named.into_iter().zip(given) {
        if name.starts_with('{') {
            found.push(value.to_owned());
        } else if name != value {
            return None;
        }
    }
    Some(found)
}

fn body<Asked: DeserializeOwned>(request: &CloudRequest) -> Result<Asked, CallError> {
    serde_json::from_slice(request.body()).map_err(|_| cannot_be_sent())
}

#[async_trait]
impl PageSignIns for StandInWire {
    async fn current(&self) -> Result<OneSignIn, PagesProblem> {
        Ok(OneSignIn {
            account: self.pages.as_whom().to_owned(),
            calls: Arc::new(self.clone()),
        })
    }
}

#[async_trait]
impl SignedCalls for StandInWire {
    async fn send(&self, request: &CloudRequest) -> Answered {
        let pages = &self.pages;
        let url = Url::parse("https://stand-in.example")
            .and_then(|base| base.join(request.target().as_str()))
            .map_err(|_| cannot_be_sent())?;
        let at = |route: Route| {
            (route.method == request.method().as_str())
                .then(|| parts(route, url.path()))
                .flatten()
        };
        let after = url
            .query_pairs()
            .find(|(name, _)| name == "after")
            .map(|(_, value)| value.into_owned());
        let after = after.as_deref();
        if let Some(named) = at(contract::READ_PAGE) {
            return json(pages.page_served(&named[0]).await);
        }
        if let Some(named) = at(contract::LIST_RELEASES) {
            return json(pages.releases_served(&named[0], after).await);
        }
        if let Some(named) = at(contract::READ_RELEASE) {
            return json(pages.release_served(&named[0], &named[1]).await);
        }
        if let Some(named) = at(contract::DOWNLOAD_FILE) {
            let served = pages.file_served(&named[0], &named[1], &named[2]).await;
            return on_wire(served, |bytes| bytes);
        }
        if let Some(named) = at(contract::READ_PAGE_TO_COPY) {
            return json(pages.page_to_copy_served(&named[0]).await);
        }
        if let Some(named) = at(contract::DOWNLOAD_FILE_TO_COPY) {
            let served = pages
                .file_to_copy_served(&named[0], &named[1], &named[2])
                .await;
            return on_wire(served, |bytes| bytes);
        }
        if let Some(named) = at(contract::SET_DRAFT) {
            return json(pages.set_draft_served(&named[0], &body(request)?).await);
        }
        if let Some(named) = at(contract::CLOSE_DRAFT) {
            return json(pages.close_draft_served(&named[0], &body(request)?).await);
        }
        if let Some(named) = at(contract::LIST_MEMBERS) {
            return json(pages.members_served(&named[0], after).await);
        }
        if let Some(named) = at(contract::INVITE_MEMBER) {
            return json(pages.invite_served(&named[0], &body(request)?).await);
        }
        if let Some(named) = at(contract::SET_MEMBER_ROLE) {
            let asked = body(request)?;
            return json(pages.set_role_served(&named[0], &named[1], &asked).await);
        }
        if let Some(named) = at(contract::REMOVE_MEMBER) {
            let asked = body(request)?;
            let served = pages.remove_served(&named[0], &named[1], &asked).await;
            return on_wire(served, |()| {
                text(&RemovedMember {
                    member: named[1].clone(),
                })
            });
        }
        if let Some(named) = at(contract::LIVE_PAGE) {
            return json(pages.live_page_served(&named[0]).await);
        }
        if let Some(named) = at(contract::LIST_SAVES) {
            return json(pages.saves_served(&named[0], after).await);
        }
        if let Some(named) = at(contract::RESTORE_SAVE) {
            let asked = body(request)?;
            return json(
                pages
                    .restore_save_served(&named[0], &named[1], &asked)
                    .await,
            );
        }
        Err(cannot_be_sent())
    }
}
