use std::sync::Arc;

use async_trait::async_trait;
use nessa_cloud_contract::{self as contract, Refusal, Refused, RemovedMember, Route};
use serde::{de::DeserializeOwned, Serialize};

use super::service::{Served, StandInPages};
use crate::domain::PagesProblem;
use crate::infrastructure::{PagesWire, WireAnswer, WireProblem, WireRequest};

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

fn refused(problem: PagesProblem) -> (u16, Refusal) {
    let message = message();
    match problem {
        PagesProblem::NotConnected => (401, Refusal::SignInRequired { message }),
        PagesProblem::Changed => (
            409,
            Refusal::Changed {
                message,
                current: 9,
            },
        ),
        PagesProblem::DraftChanged { current } => (
            409,
            Refusal::DraftChanged {
                message,
                current: current.map(|draft| *draft),
            },
        ),
        PagesProblem::AlreadyInvited => (
            409,
            Refusal::AlreadyInvited {
                message,
                member: "member_00000000000000000000000000000001".into(),
            },
        ),
        PagesProblem::NotFound => (404, Refusal::NotFound { message }),
        PagesProblem::ReleaseGone => (410, Refusal::ReleaseGone { message }),
        PagesProblem::Forbidden => (403, Refusal::Forbidden { message }),
        PagesProblem::RequestReused => (409, Refusal::RequestReused { message }),
        PagesProblem::CopiesOff => (403, Refusal::CopiesOff { message }),
        PagesProblem::PageStopped => (403, Refusal::PageStopped { message }),
        PagesProblem::CursorExpired => (410, Refusal::CursorExpired { message }),
        PagesProblem::Unavailable | PagesProblem::Unconfirmed => {
            (503, Refusal::TemporarilyUnavailable { message })
        }
        PagesProblem::Locked
        | PagesProblem::Malformed
        | PagesProblem::Paused
        | PagesProblem::LimitReached
        | PagesProblem::Refused => (
            400,
            Refusal::InvalidRequest {
                message,
                field: None,
            },
        ),
    }
}

fn on_wire<Out>(
    served: Served<Out>,
    body: impl FnOnce(Out) -> Vec<u8>,
) -> Result<WireAnswer, WireProblem> {
    match served {
        Served::NotSent => Err(WireProblem::NotSent),
        Served::NoAnswer => Err(WireProblem::NoAnswer),
        Served::Garbage => Ok(WireAnswer {
            status: 200,
            body: b"<html>".to_vec(),
        }),
        Served::Answered(Ok(answer)) => Ok(WireAnswer {
            status: 200,
            body: body(answer),
        }),
        Served::Answered(Err(problem)) => {
            let (status, error) = refused(problem);
            Ok(WireAnswer {
                status,
                body: text(&Refused { error }),
            })
        }
    }
}

fn text(value: &impl Serialize) -> Vec<u8> {
    serde_json::to_vec(value).unwrap_or_default()
}

fn json<Out: Serialize>(served: Served<Out>) -> Result<WireAnswer, WireProblem> {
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

fn body<Asked: DeserializeOwned>(request: &WireRequest) -> Result<Asked, WireProblem> {
    serde_json::from_slice(request.json.as_deref().unwrap_or_default())
        .map_err(|_| WireProblem::NotSent)
}

#[async_trait]
impl PagesWire for StandInWire {
    async fn account(&self) -> Option<String> {
        Some(self.pages.as_whom().to_owned())
    }

    async fn send(&self, request: WireRequest) -> Result<WireAnswer, WireProblem> {
        let pages = &self.pages;
        let at = |route: Route| {
            (route.method == request.method)
                .then(|| parts(route, &request.path))
                .flatten()
        };
        let after = request
            .query
            .iter()
            .find(|(name, _)| *name == "after")
            .map(|(_, value)| value.as_str());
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
            return json(pages.set_draft_served(&named[0], &body(&request)?).await);
        }
        if let Some(named) = at(contract::CLOSE_DRAFT) {
            return json(pages.close_draft_served(&named[0], &body(&request)?).await);
        }
        if let Some(named) = at(contract::LIST_MEMBERS) {
            return json(pages.members_served(&named[0], after).await);
        }
        if let Some(named) = at(contract::INVITE_MEMBER) {
            return json(pages.invite_served(&named[0], &body(&request)?).await);
        }
        if let Some(named) = at(contract::SET_MEMBER_ROLE) {
            let asked = body(&request)?;
            return json(pages.set_role_served(&named[0], &named[1], &asked).await);
        }
        if let Some(named) = at(contract::REMOVE_MEMBER) {
            let asked = body(&request)?;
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
            let asked = body(&request)?;
            return json(
                pages
                    .restore_save_served(&named[0], &named[1], &asked)
                    .await,
            );
        }
        Err(WireProblem::NotSent)
    }
}
