//! One project's issue feed (`issue.subscribe`, nessa-agent#1540):
//! `issue.changed` frames of the issues whose change number moved past the
//! last frame's cursor, and `issue.page` snapshot pages of the project by
//! number, both answered by this task through the subscription's one place
//! on the way to the writer.
//!
//! ```text
//! issue.subscribe ─▶ admit, project check ─▶ watch ─▶ head ─▶ reply {head, resumed}
//!   loop: wake ─▶ admit, project check ─▶ changed_since(position) ─▶ issue.changed
//!         issue.page ─▶ admit, project check ─▶ by_number(cursor) ─▶ reply
//! ```
//!
//! Change numbers come from one counter per owner, taken inside the write
//! transaction, so a frame never skips a change that lands while it is read
//! (`IssueTimeline.tla`). The wake is registered before every read, so a
//! write during the read or the send leaves it woken, and the next wait
//! returns at once. Access is asked again before every page and every frame;
//! once refused the subscription ends `refused` with that code. A cursor from
//! another incarnation, or past the head, is answered `resumed: false`.
//! The statechart is `docs/state/services/gateway/issue-timeline.md`.
//!
//! A wake also sends `issue.sourceChanged` when the project's issue source
//! or its sync reads differently from the last one this feed sent
//! (`issue-source-sync.md`): a run starting or ending, a page read, a source
//! set or armed.

use super::delivery::{Deadline, Outgoing, SubscriptionDeliveries};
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
use nessa_issues::domain::{Owner, ProjectId};
use nessa_protocol::product::generated::{
    product_event, product_method, ConversationSubscriptionEndReason,
    ConversationSubscriptionEnded, IssueChanged, IssueErrorCode, IssuePageCursor, IssuePageResult,
    IssueSourceChanged, IssueSubscribeResult,
};
use std::sync::Arc;
use tokio::sync::{mpsc, OwnedSemaphorePermit};
use tokio::time::Instant;

/// At most this many issues in one `issue.changed` frame.
pub(super) const FRAME_ISSUES: usize = 64;

/// One `issue.page` for the open subscription, answered by its task.
pub(super) struct PageAsk {
    pub request: String,
    pub above: u32,
    pub closed_since: Option<i64>,
    pub slot: Arc<OwnedSemaphorePermit>,
    pub reply_by: Instant,
}

/// Why the feed stops: the code its end frame carries.
enum Stop {
    /// Access or the project was refused, with this code.
    Refused(String),
    /// The store could not be read, or its numbers started again.
    SourceClosed,
    /// The writer took too long, or the socket went.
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
    /// The change number every frame so far covers.
    position: u64,
    /// The source and sync the last `issue.sourceChanged` told.
    told_source: Option<serde_json::Value>,
}

/// Serve `issue.subscribe` until the connection drops it.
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
    };
    if let Err(stop) = feed.admitted(&request).await {
        return refuse(&stop_code(&stop), slot);
    }
    // Registered before the head is read: a write after the read wakes it.
    let wake = feed.service.watch(&feed.owner, &feed.project);
    let mut notified = Box::pin(wake.notified());
    notified.as_mut().enable();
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
    // Frames first, at once: changes after a resumed cursor are already due.
    let mut due = true;
    // The source as it stands now, once the frames are out: what changed while
    // no feed was open is told too.
    let mut source_due = true;
    loop {
        if due {
            match feed.frames(&request).await {
                Ok(more) => due = more,
                Err(stop) => return feed.end(stop).await,
            }
            if due {
                // A page asked for while frames are still due is answered
                // between frames, so a long backlog never holds its reply
                // past its deadline.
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
    /// The session as it stands now may follow issues, in this project.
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

    /// Send the project's issues changed after the position, one frame of
    /// at most [`FRAME_ISSUES`] that fits. True when more may be waiting.
    async fn frames(&mut self, request: &str) -> Result<bool, Stop> {
        self.admitted(request).await?;
        let head = self
            .service
            .head(self.owner.clone())
            .await
            .map_err(|_| Stop::SourceClosed)?;
        // A store whose numbers started again is not this feed's history.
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

    /// Send `issue.sourceChanged` when the project's source and sync read
    /// differently from the last one sent. A view that cannot be read now
    /// is left for the next wake.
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

    /// Answer one `issue.page`: the project's issues by number above the
    /// cursor, as they stand now, that fit one answer.
    async fn page(&mut self, ask: PageAsk) -> Result<(), Stop> {
        let PageAsk {
            request,
            above,
            closed_since,
            slot,
            reply_by,
        } = ask;
        if let Err(stop) = self.admitted(&request).await {
            // One offer at a time: the refusal is written before the end.
            self.reply(failure(&request, &stop_code(&stop)), reply_by, slot)
                .await?;
            return Err(stop);
        }
        let page = match self
            .service
            .by_number(
                self.owner.clone(),
                self.project.clone(),
                above,
                closed_since,
            )
            .await
        {
            Ok(page) => page,
            Err(_) => {
                return self
                    .reply(
                        failure(&request, IssueErrorCode::IssuesUnavailable.as_str()),
                        reply_by,
                        slot,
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
        self.reply(success(&request, &result), reply_by, slot).await
    }

    async fn reply(
        &self,
        answer: nessa_protocol::protocol::OutgoingMessage,
        reply_by: Instant,
        slot: Arc<OwnedSemaphorePermit>,
    ) -> Result<(), Stop> {
        self.deliveries
            .offer(
                &self.id,
                Outgoing::Reply(answer),
                Deadline::Reply(reply_by),
                Some(slot),
            )
            .await
            .map_err(|_| Stop::Gone)
    }

    /// Offer a frame and wait until it is written; one late past the
    /// delivery deadline ends the subscription as lagging (row S10).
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
                // Taken just now: the socket's write timeout bounds it.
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

    /// The subscription's one terminal frame. Written by its deadline or the
    /// socket closes.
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

/// The resume point an `issue.subscribe` names, as the store's cursor.
pub(super) fn after(
    wire: Option<&nessa_protocol::product::generated::IssueCursor>,
) -> Option<IssueCursor> {
    wire.map(cursor_from)
}
