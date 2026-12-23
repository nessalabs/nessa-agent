use super::delivery::{Deadline, Outgoing, Owed, SubscriptionDeliveries};
use super::target::{Run, Target, DELIVERY_TIMEOUT};
use crate::product::{
    issue_source::{source_view, sync_status},
    issues::{cursor_from, fit, project_allowed, wire_card, wire_cursor, BoardAccess, BUDGET},
    refusals::nothing_done,
    socket::{admit_now, success},
    state::note_limit,
};
use crate::timer::clock;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_auth::domain::Owner;
use nessa_issues::application::{IssueCursor, IssuesService};
use nessa_issues::domain::{IssueId, ProjectId};
use nessa_protocol::product::generated::{
    product_event, product_method, ConversationSubscriptionEndReason,
    ConversationSubscriptionEnded, IssueChanged, IssueCounts, IssueErrorCode, IssueGithubChanged,
    IssuePageCursor, IssuePageResult, IssueProjectCount, IssueSourceChanged, IssueSubscribeResult,
    MAX_ISSUE_COUNTS_PROJECTS,
};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, OwnedSemaphorePermit};

pub(super) const FRAME_ISSUES: usize = 64;
pub(super) const COUNTS_EVERY: Duration = Duration::from_secs(60);

pub(super) struct PageAsk {
    pub request: String,
    pub above: u32,
    pub closed_since: Option<i64>,
    pub parent: Option<IssueId>,
    pub owed: Owed,
}

const _: () =
    assert!(nessa_conversation::domain::MAX_CHANNELS_PER_OWNER < MAX_ISSUE_COUNTS_PROJECTS);

pub(crate) fn counts_payload(id: &str, projects: &[(String, u64)]) -> Option<serde_json::Value> {
    if projects.len() > MAX_ISSUE_COUNTS_PROJECTS {
        return None;
    }
    let event = IssueCounts {
        subscription_id: id.to_owned(),
        projects: projects
            .iter()
            .map(|(project_id, open)| IssueProjectCount {
                project_id: project_id.clone(),
                open: *open,
            })
            .collect(),
    };
    let payload = serde_json::to_value(&event).ok()?;
    (serde_json::to_vec(&payload).ok()?.len() <= BUDGET).then_some(payload)
}

enum Stop {
    Refused(String),
    SourceClosed,
    Gone,
}

struct Feed {
    state: crate::product::state::ProductRouteState,
    session: AuthenticatedSession,
    service: Arc<IssuesService>,
    owner: Owner,
    project: Option<ProjectId>,
    deliveries: Arc<SubscriptionDeliveries>,
    id: String,
    incarnation: String,
    position: u64,
    told: u64,
    told_source: Option<(serde_json::Value, Option<u64>)>,
    told_counts: Option<Vec<(String, u64)>>,
    hidden: HashSet<ProjectId>,
    github_position: u64,
}

type Allowed = HashMap<ProjectId, bool>;

pub(super) async fn run(run: Run, mut pages: mpsc::Receiver<PageAsk>) {
    let Run {
        state,
        session,
        id,
        request,
        target,
        deliveries,
        slot,
        reply_by,
        ..
    } = run;
    let Target::Issues {
        project,
        after,
        owner,
    } = target
    else {
        return;
    };
    let refuse = |code: &str, slot: Arc<OwnedSemaphorePermit>| {
        drop(deliveries.offer(
            &id,
            Outgoing::Reply(nothing_done(&request, code)),
            Deadline::Last(clock::now() + DELIVERY_TIMEOUT),
            Some(slot),
        ));
    };
    let Some(service) = state.issues.clone() else {
        return refuse(IssueErrorCode::IssuesUnavailable.as_str(), slot);
    };
    let Ok(project) = project.as_deref().map(ProjectId::new).transpose() else {
        return refuse(IssueErrorCode::InvalidRequest.as_str(), slot);
    };
    let Some(owner) = super::super::issues::requested_owner(&session, owner.as_ref()) else {
        return refuse(IssueErrorCode::InvalidRequest.as_str(), slot);
    };
    let mut feed = Feed {
        state,
        session,
        service,
        owner,
        project,
        deliveries: deliveries.clone(),
        id: id.clone(),
        incarnation: String::new(),
        position: 0,
        told: 0,
        told_source: None,
        told_counts: None,
        hidden: HashSet::new(),
        github_position: 0,
    };
    if let Err(stop) = feed.admitted(&request).await {
        return refuse(&stop_code(&stop), slot);
    }
    let wake = feed.service.watch(&feed.owner, feed.project.as_ref());
    let mut notified = Box::pin(wake.notified());
    notified.as_mut().enable();
    feed.github_position = feed.service.linked().map_or(0, |linked| linked.head());
    let Ok(head) = feed.service.head(feed.owner.clone()).await else {
        return refuse(IssueErrorCode::IssuesUnavailable.as_str(), slot);
    };
    let resumed = after
        .as_ref()
        .filter(|_| feed.project.is_some())
        .filter(|after| {
            after.incarnation == head.incarnation && after.change_seq <= head.change_seq
        })
        .map(|after| after.change_seq);
    feed.incarnation = head.incarnation.clone();
    feed.position = resumed.unwrap_or(head.change_seq);
    feed.told = feed.position;
    let answer = success(
        &request,
        &IssueSubscribeResult {
            subscription_id: id.clone(),
            head: wire_cursor(&head),
            resumed: resumed.is_some(),
        },
    );
    if deliveries
        .offer(
            &id,
            Outgoing::Reply(answer),
            Deadline::Reply(reply_by),
            Some(slot),
        )
        .await
        .is_err()
    {
        return;
    }
    let mut due = true;
    let mut source_due = true;
    let mut counts_due = feed.project.is_none();
    let mut timer = Box::pin(clock::sleep(COUNTS_EVERY));
    loop {
        if due {
            match feed.frames(&request).await {
                Ok(more) => due = more,
                Err(stop) => return feed.end(stop).await,
            }
            if due {
                match pages.try_recv() {
                    Ok(ask) => {
                        if let Err(stop) = feed.page(ask).await {
                            return feed.end(stop).await;
                        }
                    }
                    Err(mpsc::error::TryRecvError::Disconnected) => return,
                    Err(mpsc::error::TryRecvError::Empty) => {}
                }
                continue;
            }
        }
        if source_due {
            source_due = false;
            if let Err(stop) = feed.source(&request).await {
                return feed.end(stop).await;
            }
            if let Err(stop) = feed.github(&request).await {
                return feed.end(stop).await;
            }
        }
        if counts_due {
            counts_due = false;
            if let Err(stop) = feed.counts(&request).await {
                return feed.end(stop).await;
            }
        }
        tokio::select! {
            () = notified.as_mut() => {
                notified = Box::pin(wake.notified());
                notified.as_mut().enable();
                due = true;
                source_due = true;
                counts_due = feed.project.is_none();
            }
            () = timer.as_mut() => {
                timer = Box::pin(clock::sleep(COUNTS_EVERY));
                counts_due = feed.project.is_none();
            }
            ask = pages.recv() => {
                let Some(ask) = ask else { return };
                if let Err(stop) = feed.page(ask).await {
                    return feed.end(stop).await;
                }
            }
        }
    }
}

fn stop_code(stop: &Stop) -> String {
    match stop {
        Stop::Refused(code) => code.clone(),
        Stop::SourceClosed | Stop::Gone => IssueErrorCode::IssuesUnavailable.as_str().to_owned(),
    }
}

impl Feed {
    async fn admitted(&self, request: &str) -> Result<(AuthenticatedSession, BoardAccess), Stop> {
        let current = admit_now(&self.state, &self.session, product_method::ISSUE_SUBSCRIBE)
            .await
            .map_err(|code| Stop::Refused(code.to_owned()))?;
        let refused = || Stop::Refused(IssueErrorCode::IssueNotPermitted.as_str().to_owned());
        let access = match super::super::issues::board_access(
            &self.service,
            &current,
            &self.owner,
            product_method::ISSUE_SUBSCRIBE,
        ) {
            Ok(Some(access)) => access,
            Ok(None) => return Err(refused()),
            Err(_) => return Err(Stop::SourceClosed),
        };
        let Some(project) = &self.project else {
            return match access {
                BoardAccess::Owner => Ok((current, access)),
                BoardAccess::Shared(_) => Err(refused()),
            };
        };
        match project_allowed(&self.state, &current, request, &self.owner, access, project).await {
            Ok(true) => Ok((current, access)),
            Ok(false) => Err(refused()),
            Err(_) => Err(Stop::SourceClosed),
        }
    }

    async fn sends(&self, request: &str, method: &str, project: &ProjectId) -> Result<bool, Stop> {
        let (current, _) = self.admitted(request).await?;
        let current = match admit_now(&self.state, &current, method).await {
            Ok(current) => current,
            Err("forbidden") => return Ok(false),
            Err(code) => return Err(Stop::Refused(code.to_owned())),
        };
        let access = match super::super::issues::board_access(
            &self.service,
            &current,
            &self.owner,
            method,
        ) {
            Ok(Some(access)) => access,
            Ok(None) => return Ok(false),
            Err(_) => return Err(Stop::SourceClosed),
        };
        project_allowed(&self.state, &current, request, &self.owner, access, project)
            .await
            .map_err(|_| Stop::SourceClosed)
    }

    async fn allowed(
        &self,
        (current, access): &(AuthenticatedSession, BoardAccess),
        request: &str,
        project: &ProjectId,
        seen: &mut Allowed,
    ) -> Result<bool, Stop> {
        if self.project.as_ref() == Some(project) {
            return Ok(true);
        }
        if self.project.is_some() {
            return Ok(false);
        }
        if let Some(known) = seen.get(project) {
            return Ok(*known);
        }
        let known = project_allowed(&self.state, current, request, &self.owner, *access, project)
            .await
            .map_err(|_| Stop::SourceClosed)?;
        seen.insert(project.clone(), known);
        Ok(known)
    }

    fn cursor(&self, change_seq: u64) -> IssueCursor {
        IssueCursor {
            incarnation: self.incarnation.clone(),
            change_seq,
        }
    }

    async fn frames(&mut self, request: &str) -> Result<bool, Stop> {
        let current = self.admitted(request).await?;
        let head = self
            .service
            .head(self.owner.clone())
            .await
            .map_err(|_| Stop::SourceClosed)?;
        if head.incarnation != self.incarnation {
            return Err(Stop::SourceClosed);
        }
        let changed = self
            .service
            .changed_since(
                self.owner.clone(),
                self.project.clone(),
                self.position,
                FRAME_ISSUES,
            )
            .await
            .map_err(|_| Stop::SourceClosed)?;
        if changed.is_empty() {
            return Ok(false);
        }
        let mut seen = Allowed::new();
        let mut cards = Vec::with_capacity(changed.len());
        for issue in &changed {
            let shown = self
                .allowed(&current, request, &issue.project, &mut seen)
                .await?;
            cards.push(shown.then(|| wire_card(issue)));
        }
        let mut frame = IssueChanged {
            subscription_id: self.id.clone(),
            after: wire_cursor(&self.cursor(self.told)),
            cursor: wire_cursor(&self.cursor(u64::MAX)),
            issues: Vec::new(),
        };
        let kept = fit(&frame, &cards, Option::as_ref);
        let scanned = changed[kept - 1].change_seq;
        let more = kept < changed.len() || changed.len() == FRAME_ISSUES;
        for (issue, card) in changed.iter().zip(&cards).take(kept) {
            if card.is_none() {
                self.hidden.insert(issue.project.clone());
            }
        }
        frame.issues = cards.into_iter().take(kept).flatten().collect();
        if let Some(last) = frame.issues.last().map(|card| card.change_seq) {
            frame.cursor = wire_cursor(&self.cursor(last));
            let payload = serde_json::to_value(&frame).map_err(|_| Stop::SourceClosed)?;
            self.offer(Outgoing::Event {
                name: product_event::ISSUE_CHANGED,
                payload,
            })
            .await?;
            self.told = last;
        }
        self.position = scanned;
        Ok(more)
    }

    async fn counts(&mut self, request: &str) -> Result<(), Stop> {
        let current = self.admitted(request).await?;
        let counted = self
            .service
            .project_counts(self.owner.clone())
            .await
            .map_err(|_| Stop::SourceClosed)?;
        let mut seen = Allowed::new();
        let mut projects = Vec::with_capacity(counted.len());
        for count in counted {
            if self
                .allowed(&current, request, &count.project, &mut seen)
                .await?
            {
                if self.hidden.contains(&count.project) {
                    return Err(Stop::SourceClosed);
                }
                projects.push((count.project.as_str().to_owned(), u64::from(count.open)));
            }
        }
        if self.told_counts.as_ref() == Some(&projects) {
            return Ok(());
        }
        let payload = counts_payload(&self.id, &projects).ok_or(Stop::SourceClosed)?;
        self.offer(Outgoing::Event {
            name: product_event::ISSUE_COUNTS,
            payload,
        })
        .await?;
        self.told_counts = Some(projects);
        Ok(())
    }

    async fn source(&mut self, request: &str) -> Result<(), Stop> {
        let (Some(sources), Some(project)) =
            (self.service.sources().cloned(), self.project.clone())
        else {
            return Ok(());
        };
        if !self
            .sends(request, product_method::ISSUE_READ_SOURCE, &project)
            .await?
        {
            return Ok(());
        }
        let Ok(view) = sources.view(self.owner.clone(), project.clone()).await else {
            return Ok(());
        };
        let event = IssueSourceChanged {
            subscription_id: self.id.clone(),
            project_id: project.as_str().to_owned(),
            source: source_view(&view),
            sync: sync_status(&view),
        };
        let told = (
            serde_json::to_value((&event.source, &event.sync)).map_err(|_| Stop::SourceClosed)?,
            view.row.as_ref().and_then(|row| row.provider_revision),
        );
        if self.told_source.as_ref() == Some(&told) {
            return Ok(());
        }
        let payload = serde_json::to_value(&event).map_err(|_| Stop::SourceClosed)?;
        self.offer(Outgoing::Event {
            name: product_event::ISSUE_SOURCE_CHANGED,
            payload,
        })
        .await?;
        self.told_source = Some(told);
        Ok(())
    }

    async fn github(&mut self, request: &str) -> Result<(), Stop> {
        let (Some(linked), Some(project)) = (self.service.linked().cloned(), self.project.clone())
        else {
            return Ok(());
        };
        let (changed, head) = linked.changed_since(&self.owner, &project, self.github_position);
        if changed.is_empty() {
            self.github_position = head;
            return Ok(());
        }
        if !self
            .sends(request, product_method::ISSUE_READ_GITHUB, &project)
            .await?
        {
            self.github_position = head;
            return Ok(());
        }
        for issue in changed {
            let frame = IssueGithubChanged {
                subscription_id: self.id.clone(),
                issue_id: issue.as_str().to_owned(),
            };
            let payload = serde_json::to_value(&frame).map_err(|_| Stop::SourceClosed)?;
            self.offer(Outgoing::Event {
                name: product_event::ISSUE_GITHUB_CHANGED,
                payload,
            })
            .await?;
        }
        self.github_position = head;
        Ok(())
    }

    async fn page(&mut self, ask: PageAsk) -> Result<(), Stop> {
        let PageAsk {
            request,
            above,
            closed_since,
            parent,
            owed,
        } = ask;
        let current = match self.admitted(&request).await {
            Ok(current) => current,
            Err(stop) => {
                self.reply(nothing_done(&request, &stop_code(&stop)), owed)
                    .await?;
                return Err(stop);
            }
        };
        let mut seen = Allowed::new();
        let read = match parent {
            Some(parent) => match self
                .parent_project(&current, &request, &parent, &mut seen)
                .await
            {
                Ok(Some(project)) => {
                    self.service
                        .children(self.owner.clone(), project, parent, above)
                        .await
                }
                Ok(None) => Ok(None),
                Err(stop) => {
                    self.reply(
                        nothing_done(&request, IssueErrorCode::IssuesUnavailable.as_str()),
                        owed,
                    )
                    .await?;
                    return Err(stop);
                }
            },
            None => self
                .service
                .by_number(
                    self.owner.clone(),
                    self.project.clone(),
                    above,
                    closed_since,
                )
                .await
                .map(Some),
        };
        let page = match read {
            Ok(Some(page)) => page,
            Ok(None) => {
                return self
                    .reply(
                        nothing_done(&request, IssueErrorCode::IssueNotFound.as_str()),
                        owed,
                    )
                    .await
            }
            Err(_) => {
                return self
                    .reply(
                        nothing_done(&request, IssueErrorCode::IssuesUnavailable.as_str()),
                        owed,
                    )
                    .await
            }
        };
        let mut cards = Vec::with_capacity(page.issues.len());
        for issue in &page.issues {
            let shown = match self
                .allowed(&current, &request, &issue.project, &mut seen)
                .await
            {
                Ok(shown) => shown,
                Err(stop) => {
                    self.reply(
                        nothing_done(&request, IssueErrorCode::IssuesUnavailable.as_str()),
                        owed,
                    )
                    .await?;
                    return Err(stop);
                }
            };
            if !shown {
                self.hidden.insert(issue.project.clone());
            }
            cards.push(shown.then(|| wire_card(issue)));
        }
        let mut result = IssuePageResult {
            issues: Vec::new(),
            complete: page.complete,
            cursor: None,
        };
        let kept = fit(&result, &cards, Option::as_ref);
        result.complete = page.complete && kept == cards.len();
        result.cursor = (!result.complete)
            .then(|| page.issues.get(kept.saturating_sub(1)))
            .flatten()
            .map(|issue| IssuePageCursor {
                number: u64::from(issue.number.get()),
            });
        result.issues = cards.into_iter().take(kept).flatten().collect();
        self.reply(success(&request, &result), owed).await
    }

    async fn parent_project(
        &self,
        current: &(AuthenticatedSession, BoardAccess),
        request: &str,
        parent: &IssueId,
        seen: &mut Allowed,
    ) -> Result<Option<ProjectId>, Stop> {
        if let Some(project) = &self.project {
            return Ok(Some(project.clone()));
        }
        let found = match self
            .service
            .issue(
                self.owner.clone(),
                nessa_issues::application::IssueRef::Id(parent.clone()),
            )
            .await
        {
            Ok(found) => found,
            Err(nessa_issues::application::IssueError::Unavailable) => {
                return Err(Stop::SourceClosed)
            }
            Err(_) => return Ok(None),
        };
        Ok(self
            .allowed(current, request, &found.project, seen)
            .await?
            .then_some(found.project))
    }

    async fn reply(
        &self,
        answer: nessa_protocol::protocol::OutgoingMessage,
        owed: Owed,
    ) -> Result<(), Stop> {
        let reply_by = owed.reply_by();
        self.deliveries
            .offer_owed(
                &self.id,
                Outgoing::Reply(answer),
                Deadline::Reply(reply_by),
                owed,
            )
            .await
            .map_err(|_| Stop::Gone)
    }

    async fn offer(&self, outgoing: Outgoing) -> Result<(), Stop> {
        let written = self
            .deliveries
            .offer(&self.id, outgoing, Deadline::None, None);
        tokio::pin!(written);
        tokio::select! {
            result = &mut written => result.map_err(|_| Stop::Gone),
            () = clock::sleep(DELIVERY_TIMEOUT) => {
                if self.deliveries.withdraw(&self.id) {
                    note_limit("socket.subscription_delivery_deadline");
                    self.ended(ConversationSubscriptionEndReason::Lagging, None);
                    return Err(Stop::Gone);
                }
                (&mut written).await.map_err(|_| Stop::Gone)
            }
        }
    }

    async fn end(self, stop: Stop) {
        match stop {
            Stop::Refused(code) => {
                self.ended(ConversationSubscriptionEndReason::Refused, Some(code));
            }
            Stop::SourceClosed => {
                self.ended(ConversationSubscriptionEndReason::SourceClosed, None);
            }
            Stop::Gone => {}
        }
    }

    fn ended(&self, reason: ConversationSubscriptionEndReason, code: Option<String>) {
        let Ok(payload) = serde_json::to_value(ConversationSubscriptionEnded {
            subscription_id: self.id.clone(),
            reason,
            code,
            last_event_cursor: None,
            last_delivered: None,
        }) else {
            return;
        };
        drop(self.deliveries.offer(
            &self.id,
            Outgoing::Event {
                name: product_event::ISSUE_SUBSCRIPTION_ENDED,
                payload,
            },
            Deadline::Last(clock::now() + DELIVERY_TIMEOUT),
            None,
        ));
    }
}

pub(super) fn after(
    wire: Option<&nessa_protocol::product::generated::IssueCursor>,
) -> Option<IssueCursor> {
    wire.map(cursor_from)
}

#[cfg(test)]
#[path = "../../../tests/product/issue_counts.rs"]
mod tests;
