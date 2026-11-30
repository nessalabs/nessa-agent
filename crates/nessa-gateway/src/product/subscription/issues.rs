use super::delivery::{Deadline, Outgoing, Owed, SubscriptionDeliveries};
use super::target::{Run, Target, DELIVERY_TIMEOUT};
use crate::product::{
    issue_source::{source_view, sync_status},
    issues::{cursor_from, fit, project_allowed, wire_card, wire_cursor},
    socket::{admit_now, failure, success},
    state::note_limit,
};
use crate::timer::clock;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_issues::application::{IssueCursor, IssuesService};
use nessa_issues::domain::{IssueId, Owner, ProjectId};
use nessa_protocol::product::generated::{
    product_event, product_method, ConversationSubscriptionEndReason,
    ConversationSubscriptionEnded, IssueChanged, IssueErrorCode, IssueGithubChanged,
    IssuePageCursor, IssuePageResult, IssueSourceChanged, IssueSubscribeResult,
};
use std::sync::Arc;
use tokio::sync::{mpsc, OwnedSemaphorePermit};

pub(super) const FRAME_ISSUES: usize = 64;

pub(super) struct PageAsk {
    pub request: String,
    pub above: u32,
    pub closed_since: Option<i64>,
    pub parent: Option<IssueId>,
    pub owed: Owed,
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
    project: ProjectId,
    deliveries: Arc<SubscriptionDeliveries>,
    id: String,
    incarnation: String,
    position: u64,
    told_source: Option<serde_json::Value>,
    github_position: u64,
}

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
    let Target::Issues { project, after } = target else {
        return;
    };
    let refuse = |code: &str, slot: Arc<OwnedSemaphorePermit>| {
        drop(deliveries.offer(
            &id,
            Outgoing::Reply(failure(&request, code)),
            Deadline::Last(clock::now() + DELIVERY_TIMEOUT),
            Some(slot),
        ));
    };
    let Some(service) = state.issues.clone() else {
        return refuse(IssueErrorCode::IssuesUnavailable.as_str(), slot);
    };
    let Ok(project) = ProjectId::new(&project) else {
        return refuse(IssueErrorCode::InvalidRequest.as_str(), slot);
    };
    let context = session.context();
    let owner = Owner::new(
        context.organization_id().clone(),
        context.principal_id().clone(),
    );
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
        told_source: None,
        github_position: 0,
    };
    if let Err(stop) = feed.admitted(&request).await {
        return refuse(&stop_code(&stop), slot);
    }
    let wake = feed.service.watch(&feed.owner, &feed.project);
    let mut notified = Box::pin(wake.notified());
    notified.as_mut().enable();
    feed.github_position = feed.service.linked().map_or(0, |linked| linked.head());
    let Ok(head) = feed.service.head(feed.owner.clone()).await else {
        return refuse(IssueErrorCode::IssuesUnavailable.as_str(), slot);
    };
    let resumed = after
        .as_ref()
        .filter(|after| {
            after.incarnation == head.incarnation && after.change_seq <= head.change_seq
        })
        .map(|after| after.change_seq);
    feed.incarnation = head.incarnation.clone();
    feed.position = resumed.unwrap_or(head.change_seq);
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
        tokio::select! {
            () = notified.as_mut() => {
                notified = Box::pin(wake.notified());
                notified.as_mut().enable();
                due = true;
                source_due = true;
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
    async fn admitted(&self, request: &str) -> Result<(), Stop> {
        let current = admit_now(&self.state, &self.session, product_method::ISSUE_SUBSCRIBE)
            .await
            .map_err(|code| Stop::Refused(code.to_owned()))?;
        match project_allowed(&self.state, &current, request, &self.project).await {
            Ok(true) => Ok(()),
            Ok(false) => Err(Stop::Refused(
                IssueErrorCode::IssueNotPermitted.as_str().to_owned(),
            )),
            Err(_) => Err(Stop::SourceClosed),
        }
    }

    fn cursor(&self, change_seq: u64) -> IssueCursor {
        IssueCursor {
            incarnation: self.incarnation.clone(),
            change_seq,
        }
    }

    async fn frames(&mut self, request: &str) -> Result<bool, Stop> {
        self.admitted(request).await?;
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
        let cards: Vec<_> = changed.iter().map(wire_card).collect();
        let mut frame = IssueChanged {
            subscription_id: self.id.clone(),
            after: wire_cursor(&self.cursor(self.position)),
            cursor: wire_cursor(&self.cursor(u64::MAX)),
            issues: Vec::new(),
        };
        let kept = fit(&frame, &cards, |card| Some(card));
        let last = changed[kept - 1].change_seq;
        frame.cursor = wire_cursor(&self.cursor(last));
        frame.issues = cards.into_iter().take(kept).collect();
        let more = kept < changed.len() || changed.len() == FRAME_ISSUES;
        let payload = serde_json::to_value(&frame).map_err(|_| Stop::SourceClosed)?;
        self.offer(Outgoing::Event {
            name: product_event::ISSUE_CHANGED,
            payload,
        })
        .await?;
        self.position = last;
        Ok(more)
    }

    async fn source(&mut self, request: &str) -> Result<(), Stop> {
        let Some(sources) = self.service.sources().cloned() else {
            return Ok(());
        };
        self.admitted(request).await?;
        let Ok(view) = sources.view(self.owner.clone(), self.project.clone()).await else {
            return Ok(());
        };
        let event = IssueSourceChanged {
            subscription_id: self.id.clone(),
            project_id: self.project.as_str().to_owned(),
            source: source_view(&view),
            sync: sync_status(&view),
        };
        let told =
            serde_json::to_value((&event.source, &event.sync)).map_err(|_| Stop::SourceClosed)?;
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
        let Some(linked) = self.service.linked().cloned() else {
            return Ok(());
        };
        let (changed, head) =
            linked.changed_since(&self.owner, &self.project, self.github_position);
        if changed.is_empty() {
            self.github_position = head;
            return Ok(());
        }
        self.admitted(request).await?;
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
        if let Err(stop) = self.admitted(&request).await {
            self.reply(failure(&request, &stop_code(&stop)), owed)
                .await?;
            return Err(stop);
        }
        let read = match parent {
            Some(parent) => {
                self.service
                    .children(self.owner.clone(), self.project.clone(), parent, above)
                    .await
            }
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
                        failure(&request, IssueErrorCode::IssueNotFound.as_str()),
                        owed,
                    )
                    .await
            }
            Err(_) => {
                return self
                    .reply(
                        failure(&request, IssueErrorCode::IssuesUnavailable.as_str()),
                        owed,
                    )
                    .await
            }
        };
        let cards: Vec<_> = page.issues.iter().map(wire_card).collect();
        let mut result = IssuePageResult {
            issues: Vec::new(),
            complete: page.complete,
            cursor: None,
        };
        let kept = fit(&result, &cards, |card| Some(card));
        result.complete = page.complete && kept == cards.len();
        result.cursor = (!result.complete)
            .then(|| page.issues.get(kept.saturating_sub(1)))
            .flatten()
            .map(|issue| IssuePageCursor {
                number: u64::from(issue.number.get()),
            });
        result.issues = cards.into_iter().take(kept).collect();
        self.reply(success(&request, &result), owed).await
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
