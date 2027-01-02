use super::super::issue_access::requested_owner;
use super::super::provider_probe::{guarded, Purpose};
use super::super::refusals::from_handler;
use super::super::socket::{bounded_success, failure};
use super::super::state::ProductRouteState;
use super::{execute, mirror_binding, Attempt, ResultView, UNAVAILABLE};
use crate::providers::{board::Withheld, Permit};
use crate::timer::clock::timeout;
use nessa_auth::application::{
    owner_moves::OwnersSteady,
    ports::{AccessHold, AccessSnapshot},
    session::AuthenticatedSession,
};
use nessa_contract_work::shapes::{ProviderBoard, ProviderBoardCard, ProviderIssueDiscussion};
use nessa_issues::application::{
    provider::{Binding, Checkpoint},
    Making,
};
use nessa_protocol::protocol::{OutgoingMessage, ResponseFrame};
use serde_json::Value;
use std::time::Duration;
use uuid::Uuid;

pub(in crate::product) type Guards = (AccessHold, OwnersSteady, Making, Option<Permit>);

pub(super) enum Unmoved {
    Checkpoint(Checkpoint),
    Source,
    Mirrors,
}

pub(super) struct Seen {
    pub(super) binding: Binding,
    pub(super) purpose: Purpose,
    pub(super) access: Box<AccessSnapshot>,
    pub(super) checkpoint: Unmoved,
    pub(super) permit: Option<Permit>,
}

pub(super) enum Content {
    Read(ProviderBoard),
    Mirrored {
        opened: Option<String>,
        discussion: Option<Result<ProviderIssueDiscussion, Withheld>>,
        revoked: bool,
    },
}

impl Content {
    async fn board(
        self,
        state: &ProductRouteState,
        session: &AuthenticatedSession,
        binding: &Binding,
    ) -> Result<ProviderBoard, &'static str> {
        let (opened, discussion, revoked) = match self {
            Self::Read(board) => return Ok(board),
            Self::Mirrored {
                opened,
                discussion,
                revoked,
            } => (opened, discussion, revoked),
        };
        let probe = state.probe_for(session).ok_or(UNAVAILABLE)?;
        let source = probe.mcp.as_ref().ok_or(UNAVAILABLE)?;
        let (cards, more) = if revoked {
            (Vec::new(), false)
        } else {
            source
                .mirrors
                .mirror_cards(mirror_binding(binding), MIRROR_CARDS)
                .await
                .map_err(|_| UNAVAILABLE)?
        };
        let mut discussion = match (&opened, discussion) {
            (None, _) => None,
            (Some(_), Some(Ok(discussion))) => Some(discussion),
            (Some(_), Some(Err(Withheld::Forbidden))) => return Err("not_allowed"),
            (Some(_), _) => return Err(UNAVAILABLE),
        };
        let mut cards = cards;
        if let Some(issue) = &opened {
            if !cards.iter().any(|card| card.issue.id.as_str() == issue) {
                let issue = nessa_issues::domain::IssueId::new(issue).map_err(|_| UNAVAILABLE)?;
                let card = source
                    .mirrors
                    .mirror_card(mirror_binding(binding), issue)
                    .await
                    .map_err(|_| UNAVAILABLE)?
                    .ok_or("not_allowed")?;
                cards.push(card);
            }
        }
        let issues: Vec<ProviderBoardCard> = cards
            .into_iter()
            .map(|card| ProviderBoardCard {
                close_token: None,
                reviews: None,
                discussion: if opened.as_deref() == Some(card.issue.id.as_str()) {
                    discussion.take()
                } else {
                    None
                },
                issue_id: card.issue.id.as_str().to_owned(),
                title: card.issue.title.as_str().to_owned(),
                status: nessa_issues_wire::wire_status(card.issue.status),
                native: card
                    .state
                    .unwrap_or_else(|| card.issue.status.as_str().to_owned()),
                labels: card
                    .issue
                    .labels
                    .as_slice()
                    .iter()
                    .map(|label| label.as_str().to_owned())
                    .collect(),
            })
            .collect();
        Ok(ProviderBoard {
            source_revision: binding.version,
            more,
            issues,
        })
    }
}

const MIRROR_CARDS: usize = 100;

pub(in crate::product) enum Delivers {
    Board,
    Close(Option<Box<AccessSnapshot>>),
}

impl Delivers {
    fn method(&self) -> &'static str {
        match self {
            Self::Close(_) => nessa_contract_work::methods::names::ISSUE_PROVIDERS_CLOSE_ISSUE,
            Self::Board => nessa_contract_work::methods::names::ISSUES_LIST,
        }
    }
}

pub(in crate::product) struct Ticket {
    pub state: ProductRouteState,
    pub session: AuthenticatedSession,
    pub params: Value,
    pub delivers: Delivers,
    pub response: ResponseFrame,
}

impl Ticket {
    pub(in crate::product) async fn read(self) -> Result<Ready, Box<OutgoingMessage>> {
        let id = self.response.id.clone();
        let method = self.delivers.method();
        self.ready()
            .await
            .map_err(|code| Box::new(from_handler(method, failure(&id, code))))
    }

    async fn ready(self) -> Result<Ready, &'static str> {
        let Self {
            state,
            session,
            params,
            delivers,
            response,
        } = self;
        let id = response.id.clone();
        let method = delivers.method();
        let (seen, content) = match delivers {
            Delivers::Close(snapshot) => {
                let probe = state.probe_for(&session).ok_or(UNAVAILABLE)?;
                let bound = probe.binding.as_ref().ok_or(UNAVAILABLE)?;
                let binding = Binding {
                    owner: requested_owner(&session, None).ok_or("not_allowed")?,
                    project: bound.project.clone(),
                    registration: bound.registration,
                    version: params["ifSourceRevision"].as_u64().ok_or(UNAVAILABLE)?,
                };
                let seen = Seen {
                    purpose: Purpose::Board(binding.version, binding.registration, method),
                    binding,
                    access: snapshot.ok_or("not_allowed")?,
                    checkpoint: Unmoved::Source,
                    permit: None,
                };
                (Box::new(seen), None)
            }
            Delivers::Board => {
                let attempt = Attempt::new(Uuid::new_v4());
                let read = execute(&state, &session, &id, &params, method, &attempt, None);
                let ResultView::Read(content, seen) = read.await? else {
                    return Err(UNAVAILABLE);
                };
                (seen, Some(content))
            }
        };
        Ok(Ready {
            state,
            session,
            id,
            method,
            seen,
            content,
            response,
        })
    }
}

pub(in crate::product) struct Ready {
    state: ProductRouteState,
    session: AuthenticatedSession,
    id: String,
    method: &'static str,
    seen: Box<Seen>,
    content: Option<Content>,
    response: ResponseFrame,
}

impl Ready {
    pub(in crate::product) async fn admitted(
        self,
        within: Duration,
    ) -> (OutgoingMessage, Option<Guards>) {
        let Self {
            state,
            session,
            id,
            method,
            seen,
            content,
            mut response,
        } = self;
        let request = id.clone();
        let admitting = async move {
            let binding = seen.binding.clone();
            let guards = seen.holds(&state, &session, &request).await?;
            let Some(content) = content else {
                return Ok((OutgoingMessage::Response(response), guards));
            };
            let board = content.board(&state, &session, &binding).await?;
            let mut payload = response.payload.take().ok_or(UNAVAILABLE)?;
            payload["providerBoard"] = serde_json::to_value(board).map_err(|_| UNAVAILABLE)?;
            Ok((bounded_success(&request, &payload), guards))
        };
        let admitted = match tokio::spawn(timeout(within, admitting)).await {
            Ok(Ok(admitted)) => admitted,
            Ok(Err(_)) | Err(_) => Err(UNAVAILABLE),
        };
        match admitted {
            Ok((message, guards)) => (from_handler(method, message), Some(guards)),
            Err(code) => (from_handler(method, failure(&id, code)), None),
        }
    }
}

impl Seen {
    async fn holds(
        self,
        state: &ProductRouteState,
        session: &AuthenticatedSession,
        request: &str,
    ) -> Result<Guards, &'static str> {
        let Self {
            binding,
            purpose,
            access,
            checkpoint,
            permit,
        } = self;
        let project = &binding.project;
        let (access, steady) =
            guarded(state, session, request, project, purpose, Some(&access)).await?;
        let sources = state
            .issues
            .as_ref()
            .and_then(|s| s.sources())
            .ok_or(UNAVAILABLE)?;
        let turn = sources.making(binding.owner.clone(), project.clone()).await;
        if !matches!(checkpoint, Unmoved::Mirrors) {
            let now = sources.checkpoint(binding).await.map_err(|_| UNAVAILABLE)?;
            if matches!(checkpoint, Unmoved::Checkpoint(seen) if seen != now) {
                return Err(UNAVAILABLE);
            }
        }
        Ok((access, steady, turn, permit))
    }
}
