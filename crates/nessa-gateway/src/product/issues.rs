use super::issue_access::{
    board_access, code, hold, lead_refused, requested_owner, AppReach, Asking, BoardAccess, Refused,
};
use super::{
    session_journal::SocketJournal,
    socket::{failure, success},
    state::ProductRouteState,
};
use crate::conversation::application::{ConversationCaller, ConversationService};
use crate::conversation::domain::ChannelId;
use nessa_auth::application::session::{AuthenticatedSession, ScopedAppSession};
use nessa_issues::application::{CreateIssue, IssueCursor, IssueFilter, IssueRef};
use nessa_issues::domain::{Actor, Description, EntryId, ProjectId, ThreadId, Title};
use nessa_issues_wire::{
    cursor_from, external, fit, issue_ref, labels, priority, read_page, status, wire_card,
    wire_cursor, wire_issue,
};

use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use serde::de::DeserializeOwned;

#[path = "issue_slots.rs"]
mod slots;
pub(super) use slots::{attach_slot_pages, end_slot_pages};

pub(super) async fn dispatch(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let Some(service) = state.issues.clone() else {
        return failure(
            &frame.id,
            nessa_contract_work::shapes::IssueErrorCode::IssuesUnavailable.as_str(),
        );
    };
    let named = match frame.params.get("owner") {
        None => None,
        Some(value) => {
            match serde_json::from_value::<nessa_product_values::shapes::WorkOwner>(value.clone()) {
                Ok(owner) => Some((owner.kind, owner.id)),
                Err(_) => {
                    return failure(
                        &frame.id,
                        nessa_contract_work::shapes::IssueErrorCode::InvalidRequest.as_str(),
                    )
                }
            }
        }
    };
    let Some(owner) = requested_owner(session, named.as_ref()) else {
        return failure(
            &frame.id,
            nessa_contract_work::shapes::IssueErrorCode::InvalidRequest.as_str(),
        );
    };
    let _held = match hold(state, session, &owner, frame.method.as_str()).await {
        Ok(held) => held,
        Err(code) => return failure(&frame.id, code.as_str()),
    };
    if frame.method == "issue.slotClose" {
        return slots::close_page(state, &frame);
    }
    let access = match board_access(&service, session, &owner, frame.method.as_str()) {
        Ok(Some(access)) => access,
        Ok(None) => {
            slots::end_named_page(state, &frame);
            return failure(
                &frame.id,
                nessa_contract_work::shapes::IssueErrorCode::IssueNotPermitted.as_str(),
            );
        }
        Err(_) => {
            return failure(
                &frame.id,
                nessa_contract_work::shapes::IssueErrorCode::IssuesUnavailable.as_str(),
            )
        }
    };
    let call = Call {
        asking: Asking {
            state,
            session,
            service: &service,
            owner,
            access,
            app: None,
            method: &frame.method,
            request: &frame.id,
        },
        author: Actor::Person(session.context().principal_id().clone()),
        frame: &frame,
    };
    if access == BoardAccess::Owner {
        let sources = service.sources().cloned();
        if let Some(answer) =
            super::issue_source::dispatch(state, session, sources, &call.asking.owner, &frame).await
        {
            return answer;
        }
    }
    let answer = match frame.method.as_str() {
        "issue.create" => call.create().await,
        "issue.list" => call.list().await,
        "issue.read" => call.read().await,
        "issue.slot" => call.slot().await,
        "issue.slotCall" => call.slot_call().await,
        _ => Err(Refused::Invalid),
    };
    match answer {
        Ok(value) => success(&frame.id, &value),
        Err(refused) => failure(&frame.id, code(&refused).as_str()),
    }
}

pub(super) async fn dispatch_for_app(
    state: &ProductRouteState,
    app_session: &ScopedAppSession,
    journal: &SocketJournal,
    project: &str,
    frame: RequestFrame,
) -> OutgoingMessage {
    let app = app_session.app_identity();
    let Some(service) = state.issues.clone() else {
        return failure(
            &frame.id,
            nessa_contract_work::shapes::IssueErrorCode::IssuesUnavailable.as_str(),
        );
    };
    let Some(conversations) = state.conversation.service.as_ref() else {
        return failure(
            &frame.id,
            nessa_contract_work::shapes::IssueErrorCode::IssuesUnavailable.as_str(),
        );
    };
    let (Ok(channel), Ok(scope)) = (ChannelId::new(project), ProjectId::new(project)) else {
        return failure(
            &frame.id,
            nessa_contract_work::shapes::IssueErrorCode::IssueNotPermitted.as_str(),
        );
    };
    let owner = match conversations.channel_owner(&channel).await {
        Ok(Some(owner)) => owner,
        Ok(None) | Err(_) => {
            return failure(
                &frame.id,
                nessa_contract_work::shapes::IssueErrorCode::IssueNotPermitted.as_str(),
            )
        }
    };
    let call = Call {
        asking: Asking {
            state,
            session: app,
            service: &service,
            owner,
            access: BoardAccess::Owner,
            app: Some(AppReach {
                session: app_session,
                own: scope,
            }),
            method: &frame.method,
            request: &frame.id,
        },
        author: Actor::App {
            app: app_session.binding().app().clone(),
            person: app_session.binding().person().clone(),
        },
        frame: &frame,
    };
    let gate = super::conversation::caller(app, frame.id.clone());
    let answer = match frame.method.as_str() {
        "issue.create" => call.create_for_app(conversations, &gate).await,
        "issue.list" => unfenced(conversations, &gate, call.list()).await,
        "issue.read" => unfenced(conversations, &gate, call.read()).await,
        _ => Err(Refused::Invalid),
    };
    if matches!(answer, Err(Refused::Denied)) {
        journal.denied(app, &frame.method);
    }
    match answer {
        Ok(value) => success(&frame.id, &value),
        Err(refused) => failure(&frame.id, code(&refused).as_str()),
    }
}

async fn unfenced(
    conversations: &ConversationService,
    gate: &ConversationCaller,
    work: impl std::future::Future<Output = Answer>,
) -> Answer {
    conversations
        .while_unfenced(gate, work)
        .await
        .map_err(|_| Refused::Project)?
}

struct Call<'a> {
    asking: Asking<'a>,
    author: Actor,
    frame: &'a RequestFrame,
}

type Answer = Result<serde_json::Value, Refused>;

fn json<T: serde::Serialize>(value: &T) -> Answer {
    serde_json::to_value(value).map_err(|_| Refused::Unavailable)
}

impl Call<'_> {
    fn params<T: DeserializeOwned>(&self) -> Result<T, Refused> {
        serde_json::from_value(self.frame.params.clone()).map_err(|_| Refused::Invalid)
    }

    fn sent_null(&self, field: &str) -> bool {
        self.frame
            .params
            .get(field)
            .is_some_and(serde_json::Value::is_null)
    }

    async fn create(&self) -> Answer {
        let (mut create, lead) = self.prepared_create().await?;
        let started = match lead {
            Some(start) => {
                let thread = self
                    .asking
                    .threads()
                    .start_lead(&create.project, &start)
                    .await?;
                create.lead = Some(thread.clone());
                Some(thread)
            }
            None => None,
        };
        self.land_create(create, started).await
    }

    async fn create_for_app(
        &self,
        conversations: &ConversationService,
        gate: &ConversationCaller,
    ) -> Answer {
        let (mut create, start) = self.prepared_create().await?;
        let Some(start) = start else {
            return unfenced(conversations, gate, self.land_create(create, None)).await;
        };
        let lead = self.asking.threads().lead(&create.project, &start).await?;
        let thread = lead.thread()?;
        create.lead = Some(thread.clone());
        conversations
            .create_then_while_unfenced(
                lead.id,
                lead.caller,
                lead.requested,
                gate,
                self.land_create(create, Some(thread)),
            )
            .await
            .map_err(lead_refused)?
            .map_err(|_| Refused::Project)?
    }

    async fn prepared_create(
        &self,
    ) -> Result<
        (
            CreateIssue,
            Option<nessa_contract_work::shapes::IssueStartLead>,
        ),
        Refused,
    > {
        if [
            "description",
            "priority",
            "labels",
            "parent",
            "external",
            "leadThreadId",
            "startLead",
        ]
        .iter()
        .any(|field| self.sent_null(field))
        {
            return Err(Refused::Invalid);
        }
        let params: nessa_contract_work::shapes::IssueCreateParams = self.params()?;
        let project = ProjectId::new(&params.project_id).map_err(|_| Refused::Invalid)?;
        let title = Title::new(&params.title).map_err(|_| Refused::Invalid)?;
        self.asking.project_allowed(&project).await?;
        if let (Some(_), Some(parent)) = (&self.asking.app, params.parent.as_deref()) {
            self.asking.allowed_issue(parent).await?;
        }
        let mut create = CreateIssue {
            project,
            title,
            description: Description::new(params.description.as_deref().unwrap_or(""))
                .map_err(|_| Refused::Invalid)?,
            priority: params.priority.map(priority).unwrap_or_default(),
            labels: labels(params.labels.unwrap_or_default())?,
            parent: params.parent.as_deref().map(issue_ref).transpose()?,
            external: params
                .external
                .unwrap_or_default()
                .iter()
                .map(external)
                .collect::<Result<_, _>>()?,
            lead: None,
        };
        match (params.lead_thread_id, params.start_lead) {
            (Some(_), Some(_)) => Err(Refused::Invalid),
            (Some(thread), None) => {
                create.lead = Some(self.asking.threads().thread(&thread).await?);
                Ok((create, None))
            }
            (None, start) => Ok((create, start)),
        }
    }

    async fn land_create(&self, create: CreateIssue, started: Option<ThreadId>) -> Answer {
        let project = create.project.clone();
        let steady = self.asking.state.owner_moves().steady().await;
        if let Err(refused) = self.asking.project_allowed(&project).await {
            drop(steady);
            self.asking.threads().abandon(started).await;
            return Err(refused);
        }
        let created = self
            .asking
            .service
            .create(
                self.asking.owner.clone(),
                self.author.clone(),
                create,
                &steady,
            )
            .await;
        drop(steady);
        let issue = match created {
            Ok(issue) => issue,
            Err(error) => {
                self.asking.threads().abandon(started).await;
                return Err(error.into());
            }
        };
        json(&nessa_contract_work::shapes::IssueCreateResult {
            issue: wire_issue(&issue),
        })
    }

    async fn list(&self) -> Answer {
        if ["projectId", "status", "includeClosed", "before"]
            .iter()
            .any(|field| self.sent_null(field))
        {
            return Err(Refused::Invalid);
        }
        let params: nessa_contract_work::shapes::IssueListParams = self.params()?;
        let project = params
            .project_id
            .as_deref()
            .map(ProjectId::new)
            .transpose()
            .map_err(|_| Refused::Invalid)?
            .or_else(|| self.asking.app.as_ref().map(|app| app.own.clone()));
        match (&project, self.asking.access) {
            (Some(project), _) => self.asking.project_allowed(project).await?,
            (None, BoardAccess::Owner) => {}
            (None, BoardAccess::Shared(_)) => return Err(Refused::Project),
        }
        let filter = IssueFilter {
            project,
            include_closed: params.include_closed.unwrap_or(false),
            status: params.status.map(status),
        };
        let page = self
            .asking
            .service
            .list(
                self.asking.owner.clone(),
                filter,
                params.before.as_ref().map(cursor_from),
            )
            .await?;
        let mut asked: Vec<(ProjectId, bool)> = Vec::new();
        let mut cards = Vec::with_capacity(page.issues.len());
        for issue in &page.issues {
            let shown = match asked.iter().find(|(seen, _)| seen == &issue.project) {
                Some((_, shown)) => *shown,
                None => {
                    let shown = match self.asking.project_allowed(&issue.project).await {
                        Ok(()) => true,
                        Err(Refused::Denied | Refused::Project) => false,
                        Err(other) => return Err(other),
                    };
                    asked.push((issue.project.clone(), shown));
                    shown
                }
            };
            cards.push((issue.change_seq, shown.then(|| wire_card(issue))));
        }
        let head = listed_head(
            &page.head,
            self.asking.app.is_some(),
            cards.iter().map(|(seq, _)| *seq),
        );
        let mut result = nessa_contract_work::shapes::IssueListResult {
            provider_board: None,
            issues: Vec::new(),
            before: None,
            head: wire_cursor(&head),
            more: page.more,
            restarted: page.restarted.then_some(true),
        };
        let kept = fit(&result, &cards, |(_, card)| card.as_ref());
        if kept < cards.len() {
            result.more = true;
        }
        result.before = kept
            .checked_sub(1)
            .map(|last| nessa_contract_work::shapes::IssueCursor {
                incarnation: page.head.incarnation.clone(),
                change_seq: cards[last].0,
            });
        result.issues = cards
            .into_iter()
            .take(kept)
            .filter_map(|(_, card)| card)
            .collect();
        json(&result)
    }

    async fn read(&self) -> Answer {
        let params: nessa_contract_work::shapes::IssueReadParams = self.params()?;
        let before = match params.before.as_deref() {
            None => None,
            Some(entry) => Some(EntryId::new(entry).map_err(|_| Refused::Invalid)?),
        };
        let id = self.asking.allowed_issue(&params.issue).await?.id;
        let read = self
            .asking
            .service
            .read(self.asking.owner.clone(), IssueRef::Id(id), before)
            .await?;
        json(&read_page(&read.issue, &read.entries, read.more))
    }
}

fn listed_head(board: &IssueCursor, app: bool, shown: impl Iterator<Item = u64>) -> IssueCursor {
    if !app {
        return board.clone();
    }
    IssueCursor {
        incarnation: board.incarnation.clone(),
        change_seq: shown.max().unwrap_or(0),
    }
}

#[cfg(test)]
#[path = "../../tests/product/issues.rs"]
mod tests;
