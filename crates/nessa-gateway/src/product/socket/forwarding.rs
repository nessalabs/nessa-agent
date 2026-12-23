use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use nessa_auth::application::ports::AccessError;
use nessa_auth::application::session::{AuthenticatedSession, ReadCurrentSession};
use nessa_protocol::product::generated::{
    product_event, product_method, PermissionReviewNotice, PermissionReviewWaiting, RuleChanged,
};
use nessa_protocol::product_contract::generated::SessionCloseReason;
use nessa_protocol::protocol::{EventFrame, OutgoingMessage, RequestFrame, MAX_PAYLOAD_BYTES};
use tokio::sync::{mpsc, watch, Semaphore};

use super::standing::{close_reason, current_session_now};
use super::writer::{QueuedResponse, WireResponse};
use crate::conversation::application::{
    AccessDecision, ReviewBoard, ReviewNoticeAuditFailure, ReviewNoticeClaim, WindowCommand,
};
use crate::product::event_sequence::EventSequence;
use crate::product::read_access::ReviewNoticeVisibility;
use crate::product::state::ProductRouteState;

pub(super) async fn forward_browser_agent(
    mut feed: crate::conversation::application::BrowserAgentFeed,
    send: mpsc::Sender<QueuedResponse>,
    slots: Arc<Semaphore>,
) {
    let _reset = BrowserAgentReset {
        send: send.clone(),
        slots: Arc::clone(&slots),
    };
    if !send_browser_snapshot(&feed, &send, &slots).await {
        return;
    }
    loop {
        match feed.recv().await {
            Ok(signal) => {
                if !send_browser_signal(&signal, &send, &slots).await {
                    break;
                }
            }
            Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                if !send_browser_snapshot(&feed, &send, &slots).await {
                    break;
                }
            }
            Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
        }
    }
}

pub(super) async fn send_browser_snapshot(
    feed: &crate::conversation::application::BrowserAgentFeed,
    send: &mpsc::Sender<QueuedResponse>,
    slots: &Arc<Semaphore>,
) -> bool {
    for signal in feed.snapshot() {
        if !send_browser_signal(&signal, send, slots).await {
            return false;
        }
    }
    true
}

pub(super) async fn send_browser_signal(
    signal: &crate::conversation::application::BrowserAgentSignal,
    send: &mpsc::Sender<QueuedResponse>,
    slots: &Arc<Semaphore>,
) -> bool {
    let Ok(permit) = slots.clone().acquire_owned().await else {
        return false;
    };
    let queued = QueuedResponse {
        message: WireResponse::Pushed {
            name: "browser.agent",
            payload: Box::new(serde_json::json!({
                "tab": signal.tab,
                "active": signal.active,
                "reset": signal.reset,
                "tabs": signal.tabs,
            })),
        },
        _slot: Arc::new(permit),
        _record_work: None,
        _mount: None,
    };
    send.send(queued).await.is_ok()
}

pub(super) struct BrowserAgentReset {
    pub(super) send: mpsc::Sender<QueuedResponse>,
    pub(super) slots: Arc<Semaphore>,
}

impl Drop for BrowserAgentReset {
    fn drop(&mut self) {
        let Ok(permit) = self.slots.clone().try_acquire_owned() else {
            return;
        };
        let _ = self.send.try_send(QueuedResponse {
            message: WireResponse::Pushed {
                name: "browser.agent",
                payload: Box::new(serde_json::json!({
                    "tab": "",
                    "active": false,
                    "reset": true,
                    "tabs": [],
                })),
            },
            _slot: Arc::new(permit),
            _record_work: None,
            _mount: None,
        });
    }
}

/// Send each change asked of this connection's window, in the order asked.
/// A command waits for a place on the ordinary lane as a review notice does.
pub(super) async fn forward_window_commands(
    mut commands: mpsc::Receiver<WindowCommand>,
    send: mpsc::Sender<QueuedResponse>,
    slots: Arc<Semaphore>,
) {
    while let Some(command) = commands.recv().await {
        let Ok(permit) = slots.clone().acquire_owned().await else {
            break;
        };
        let queued = QueuedResponse {
            message: WireResponse::WindowCommand {
                payload: Box::new(crate::product::workspace::command(&command)),
            },
            _slot: Arc::new(permit),
            _record_work: None,
            _mount: None,
        };
        if send.send(queued).await.is_err() {
            break;
        }
    }
}

pub(super) const PAIRING_WAITING_EXPIRY_FLOOR_MS: u64 = 1_000;

pub(super) async fn forward_pairing_waiting(
    changes: watch::Receiver<u64>,
    send: mpsc::Sender<QueuedResponse>,
    slots: Arc<Semaphore>,
    state: ProductRouteState,
    session: AuthenticatedSession,
) {
    let clock = Arc::clone(&state.clock);
    crate::product::pairing_waiting::forward_snapshots(
        changes,
        || crate::product::pairing::waiting(&state, &session),
        |payload, generation| {
            let send = send.clone();
            let slots = Arc::clone(&slots);
            async move {
                let Ok(permit) = slots.acquire_owned().await else {
                    return false;
                };
                let queued = QueuedResponse {
                    message: WireResponse::PairingWaiting {
                        payload: Box::new(payload),
                        generation,
                    },
                    _slot: Arc::new(permit),
                    _record_work: None,
                    _mount: None,
                };
                send.send(queued).await.is_ok()
            }
        },
        |at| {
            Duration::from_millis(
                at.saturating_sub(clock.unix_milliseconds())
                    .max(PAIRING_WAITING_EXPIRY_FLOOR_MS),
            )
        },
    )
    .await;
}

pub(super) async fn admit_rule_changes_session(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
) -> Result<AuthenticatedSession, &'static str> {
    let current = current_session_now(state, session).await?;
    let frame = RequestFrame {
        kind: "req".to_owned(),
        id: String::new(),
        method: product_method::PROJECT_RULES.to_owned(),
        params: serde_json::Value::Null,
    };
    crate::product::read_access::admit_request(state, &current, &frame).await?;
    Ok(current)
}

pub(super) async fn forward_rule_changes(
    service: Arc<crate::conversation::application::ConversationService>,
    mut updates: tokio::sync::broadcast::Receiver<
        crate::conversation::application::RuleChangeNotice,
    >,
    send: mpsc::Sender<QueuedResponse>,
    slots: Arc<Semaphore>,
    state: ProductRouteState,
    session: AuthenticatedSession,
) {
    let Ok(mut session) = admit_rule_changes_session(&state, &session).await else {
        return;
    };
    loop {
        let payload = match updates.recv().await {
            Ok(notice) => {
                if notice.organization_id != *session.context().organization_id() {
                    continue;
                }
                if notice
                    .owner_principal
                    .as_ref()
                    .is_some_and(|owner| owner != session.context().principal_id())
                {
                    continue;
                }
                let Ok(current) = admit_rule_changes_session(&state, &session).await else {
                    return;
                };
                session = current;
                if notice.organization_id != *session.context().organization_id() {
                    continue;
                }
                if notice
                    .owner_principal
                    .as_ref()
                    .is_some_and(|owner| owner != session.context().principal_id())
                {
                    continue;
                }
                let caller =
                    crate::product::conversation::caller(&session, "rule-changed".to_owned());
                let admitted = service
                    .admits_project_read(&caller, &notice.project_id)
                    .await
                    .unwrap_or(false);
                if !admitted {
                    continue;
                }
                RuleChanged {
                    project_id: notice.project_id,
                    rule_id: notice.rule_id,
                    rev: notice.rev,
                }
            }
            Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                let Ok(current) = admit_rule_changes_session(&state, &session).await else {
                    return;
                };
                session = current;
                RuleChanged {
                    project_id: crate::conversation::domain::ChannelId::DEFAULT.to_owned(),
                    rule_id: None,
                    rev: 0,
                }
            }
            Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
        };
        let Ok(permit) = slots.clone().acquire_owned().await else {
            break;
        };
        let queued = QueuedResponse {
            message: WireResponse::RuleChanged {
                payload: Box::new(payload),
            },
            _slot: Arc::new(permit),
            _record_work: None,
            _mount: None,
        };
        if send.send(queued).await.is_err() {
            break;
        }
    }
}

pub(super) async fn forward_doc_signals(
    mut signals: crate::live_docs::DocSignals,
    send: mpsc::Sender<QueuedResponse>,
) {
    let slots = Arc::new(Semaphore::new(crate::live_docs::DOC_EVENT_SLOTS));
    while let Some(crate::live_docs::DocSignal { name, payload }) = signals.recv().await {
        let Ok(permit) = slots.clone().acquire_owned().await else {
            break;
        };
        let queued = QueuedResponse {
            message: WireResponse::Pushed {
                name,
                payload: Box::new(payload),
            },
            _slot: Arc::new(permit),
            _record_work: None,
            _mount: None,
        };
        if send.send(queued).await.is_err() {
            break;
        }
    }
}

/// Send each terminal event for this connection, in the order its views
/// were given them. A `Listed` reads the owner's list as it is now.
pub(super) async fn forward_terminal_signals(
    mut signals: crate::terminal::TerminalSignals,
    hub: Arc<crate::terminal::TerminalHub>,
    owner: crate::terminal::TerminalOwner,
    send: mpsc::Sender<QueuedResponse>,
    slots: Arc<Semaphore>,
) {
    use crate::terminal::TerminalSignal;
    use nessa_protocol::product::generated::{TerminalListed, TerminalOutput};
    while let Some(signal) = signals.recv().await {
        let (name, payload) = match signal {
            TerminalSignal::Output {
                terminal_id,
                view_id,
                message,
            } => (
                product_event::TERMINAL_OUTPUT,
                serde_json::to_value(TerminalOutput {
                    terminal_id,
                    view_id,
                    message,
                }),
            ),
            TerminalSignal::Listed => (
                product_event::TERMINAL_LISTED,
                serde_json::to_value(TerminalListed {
                    terminals: hub
                        .list(&owner)
                        .iter()
                        .map(crate::product::terminal::summary)
                        .collect(),
                }),
            ),
        };
        let Ok(payload) = payload else {
            continue;
        };
        let Ok(permit) = slots.clone().acquire_owned().await else {
            break;
        };
        let queued = QueuedResponse {
            message: WireResponse::Pushed {
                name,
                payload: Box::new(payload),
            },
            _slot: Arc::new(permit),
            _record_work: None,
            _mount: None,
        };
        if send.send(queued).await.is_err() {
            break;
        }
    }
}

/// Publish the reviews still waiting, then wait for the next change.
///
/// Each frame is the whole set, so a missed one is repaired by the next and
/// a surface that connects while a review is up sees it. The writer takes
/// the frame's sequence number as it sends, with the socket's other events.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ReviewNoticePublicationFailure {
    Audit(ReviewNoticeAuditFailure),
    Authority(AccessError),
    /// Every selection pass was thrown away; each entry says which check
    /// threw that pass away, in order.
    Unstable(SpentSelectionPasses),
}

/// Most selection passes one publication may throw away before it closes the
/// socket. Each pass writes audit records, so the bound keeps a socket whose
/// access never settles from writing them without end.
pub(super) const MAX_SELECTION_PASSES: usize = 3;

/// The check that threw a selection pass away. It names the check only, never
/// a conversation, review, principal or revision, so it can be logged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SelectionDiscard {
    /// Two audited reviews were selected under different authority revisions.
    MixedAuthorityRevisions,
    /// The session's authority revision moved after the reviews were selected.
    AuthorityMoved,
    /// Two reviews of one conversation were selected with different claims.
    ClaimsDisagreed,
    /// A selected review's claim no longer names the current conversation row.
    ClaimChanged,
    /// The board's visibility moved, or a counter was spent, during selection.
    VisibilityMoved,
}

/// The checks that threw away each pass of one publication, in order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct SpentSelectionPasses(pub(super) [Option<SelectionDiscard>; MAX_SELECTION_PASSES]);

impl SpentSelectionPasses {
    pub(super) fn spent(&self) -> usize {
        self.0.iter().filter(|pass| pass.is_some()).count()
    }

    pub(super) fn exhausted(&self) -> bool {
        self.spent() == MAX_SELECTION_PASSES
    }

    pub(super) fn discard(&mut self, reason: SelectionDiscard) {
        let spent = self.spent();
        self.0[spent] = Some(reason);
    }
}

impl ReviewNoticePublicationFailure {
    pub(super) fn close_reason(self) -> SessionCloseReason {
        match self {
            Self::Authority(error) => close_reason(error),
            Self::Audit(_) | Self::Unstable(_) => SessionCloseReason::TemporaryUnavailable,
        }
    }
}

pub(super) async fn forward_review_notices(
    board: Arc<dyn ReviewBoard>,
    send: mpsc::Sender<QueuedResponse>,
    slots: Arc<Semaphore>,
    state: ProductRouteState,
    session: AuthenticatedSession,
    mut authority_updates: watch::Receiver<u64>,
) -> Result<(), ReviewNoticePublicationFailure> {
    // Passes spent because access itself moved while selecting: who may see
    // what, or the authority revision. Those are rare, and each pass writes
    // audit records, so continuous change closes the socket. Reviews coming
    // and going on the board are ordinary traffic: under many busy agents the
    // board can change during every audit, and closing every socket for it
    // dropped clients mid-command. A pass the board alone outdated is
    // published, less what settled meanwhile.
    let mut passes = SpentSelectionPasses::default();
    'snapshots: loop {
        if passes.exhausted() {
            return Err(ReviewNoticePublicationFailure::Unstable(passes));
        }
        let (generation, reviews) = board.current();
        let visibility = board.visibility();
        // Observe before either await: a later authority update stays pending
        // while this admitted snapshot filters or waits for publication capacity.
        drop(authority_updates.borrow_and_update());
        let mut visible = Vec::with_capacity(reviews.len());
        let mut selected_revision = None;
        let mut admitted_claims: Vec<ReviewNoticeClaim> = Vec::new();
        for review in reviews {
            let selection = crate::product::read_access::may_see_review(&state, &session, &review)
                .await
                .map_err(ReviewNoticePublicationFailure::Audit)?;
            match selection {
                ReviewNoticeVisibility::Hidden => {}
                ReviewNoticeVisibility::Paired => visible.push(review),
                ReviewNoticeVisibility::Audited(selection) => {
                    let revision = selection.authority_revision();
                    if selected_revision.is_some_and(|earlier| earlier != revision) {
                        passes.discard(SelectionDiscard::MixedAuthorityRevisions);
                        continue 'snapshots;
                    }
                    selected_revision = Some(revision);
                    admitted_claims.push(selection.metadata_claim().clone());
                    if matches!(selection.decision(), AccessDecision::Allow { .. }) {
                        visible.push(review);
                    }
                }
            }
        }
        if let Some(revision) = selected_revision {
            let current = (ReadCurrentSession {
                access: state.access.as_ref(),
                clock: state.clock.as_ref(),
            })
            .execute(&session)
            .await
            .map_err(ReviewNoticePublicationFailure::Authority)?;
            if current.revision != revision {
                passes.discard(SelectionDiscard::AuthorityMoved);
                continue 'snapshots;
            }
            // The claim was read with the row Cedar saw. It still has to name
            // that row at this authority snapshot. The board is checked after
            // this await; checking it before would admit a candidate the board
            // drops while the claim read waits.
            let Some(metadata) = state.reads.review_metadata.as_ref() else {
                return Err(ReviewNoticePublicationFailure::Audit(
                    ReviewNoticeAuditFailure::Unavailable,
                ));
            };
            let mut by_conversation = HashMap::new();
            for claim in &admitted_claims {
                if by_conversation
                    .insert(claim.conversation_id().clone(), claim)
                    .is_some_and(|earlier| earlier != claim)
                {
                    passes.discard(SelectionDiscard::ClaimsDisagreed);
                    continue 'snapshots;
                }
            }
            for claim in by_conversation.values() {
                let current_claim = metadata.review_claim_current(claim).await.map_err(|_| {
                    ReviewNoticePublicationFailure::Audit(ReviewNoticeAuditFailure::Unavailable)
                })?;
                if !current_claim {
                    passes.discard(SelectionDiscard::ClaimChanged);
                    continue 'snapshots;
                }
            }
            if !board.is_current(generation, visibility) {
                // A spent counter never matches, so it counts as access moving.
                let board_moved = current.revision == revision
                    && board.visibility() == visibility
                    && generation != u64::MAX
                    && visibility != u64::MAX;
                if !board_moved {
                    passes.discard(SelectionDiscard::VisibilityMoved);
                    continue 'snapshots;
                }
                // Only the board moved, with the same access: this selection
                // still holds for every review it kept that is still waiting,
                // so it is published without those that settled, under the
                // generation it was taken at. The board is past that
                // generation, so the next pass starts at once and adds what
                // came since. Redoing it instead never finished while busy
                // agents changed the board during every audit, and no card
                // was shown until its review was denied for want of an answer.
                let (_, waiting) = board.current();
                visible.retain(|review| waiting.contains(review));
            }
        }
        // Stable audited selection admits this candidate. As with other gateway
        // responses, its subsequent UI-capacity wait may finish after revocation;
        // an authority update stays pending for the next replacement.
        // One title read per conversation, however many of its reviews wait.
        let mut titles = HashMap::<String, Option<String>>::new();
        let mut reviews = Vec::with_capacity(visible.len());
        for review in visible {
            let title = match titles.get(&review.conversation_id) {
                Some(title) => title.clone(),
                None => {
                    let title = review_title(&state, &review.conversation_id).await;
                    titles.insert(review.conversation_id.clone(), title.clone());
                    title
                }
            };
            reviews.push(PermissionReviewNotice {
                conversation_id: review.conversation_id,
                execution_id: review.execution_id,
                permission_id: review.permission_id,
                tool: review.tool,
                title,
            });
        }
        let payload = fitted_review_set(reviews);
        let Ok(permit) = slots.clone().acquire_owned().await else {
            break;
        };
        let queued = QueuedResponse {
            message: WireResponse::ReviewWaiting {
                payload,
                generation,
            },
            _slot: Arc::new(permit),
            _record_work: None,
            _mount: None,
        };
        if send.send(queued).await.is_err() {
            break;
        }
        passes = SpentSelectionPasses::default();
        tokio::select! {
            () = board.wait_after(generation) => {}
            () = board.wait_for_visibility(visibility) => {}
            changed = authority_updates.changed() => {
                if changed.is_err() {
                    break;
                }
            }
        }
    }
    Ok(())
}

/// The conversation's name as `conversation.list` shows it, so a notice can
/// name a conversation its client has not listed yet: a review can reach a
/// client before the list frame that names its conversation.
pub(super) async fn review_title(
    state: &ProductRouteState,
    conversation_id: &str,
) -> Option<String> {
    let conversations = state.conversation.service.as_ref()?;
    let id = crate::product::conversation::conversation_id(conversation_id).ok()?;
    conversations.title(&id).await
}

/// Room an event frame needs around its payload: its kind, name, number
/// and generation.
pub(super) const REVIEW_FRAME_ROOM: usize = 512;

/// The waiting set, without titles when they would take it past one frame:
/// a frame over the limit closes the socket, and the client that reconnects
/// is sent the same set again. A notice without a title names the
/// conversation by id.
pub(super) fn fitted_review_set(reviews: Vec<PermissionReviewNotice>) -> PermissionReviewWaiting {
    let mut set = PermissionReviewWaiting { reviews };
    let fits = serde_json::to_vec(&set)
        .is_ok_and(|bytes| bytes.len() + REVIEW_FRAME_ROOM <= MAX_PAYLOAD_BYTES as usize);
    if !fits {
        for review in &mut set.reviews {
            review.title = None;
        }
    }
    set
}

/// Give a waiting-review snapshot the next event number. Any other message
/// is unchanged. `None` when the numbering is spent: the socket keeps going,
/// and a later change of the set is sent with a number if one remains.
pub(super) fn number_review_notice(
    message: WireResponse,
    sequence: &EventSequence,
) -> Option<WireResponse> {
    if let WireResponse::Pushed { name, payload } = &message {
        let seq = sequence.next()?;
        let frame = EventFrame::push(name, payload.as_ref(), seq, 0).ok()?;
        return Some(WireResponse::ordinary(OutgoingMessage::Event(frame)));
    }
    if let WireResponse::WindowCommand { payload } = &message {
        let seq = sequence.next()?;
        let frame = EventFrame::push(
            product_event::WORKSPACE_COMMAND,
            payload,
            seq,
            payload.command_id,
        )
        .ok()?;
        return Some(WireResponse::ordinary(OutgoingMessage::Event(frame)));
    }
    if let WireResponse::PairingWaiting {
        payload,
        generation,
    } = &message
    {
        let seq = sequence.next()?;
        let frame =
            EventFrame::push(product_event::PAIRING_WAITING, payload, seq, *generation).ok()?;
        return Some(WireResponse::ordinary(OutgoingMessage::Event(frame)));
    }
    if let WireResponse::RuleChanged { payload } = &message {
        let seq = sequence.next()?;
        let frame = EventFrame::push(product_event::RULE_CHANGED, payload, seq, 0).ok()?;
        return Some(WireResponse::ordinary(OutgoingMessage::Event(frame)));
    }
    let WireResponse::ReviewWaiting {
        payload,
        generation,
    } = message
    else {
        return Some(message);
    };
    let seq = sequence.next()?;
    let frame = EventFrame::push(
        product_event::PERMISSION_REVIEW_WAITING,
        &payload,
        seq,
        generation,
    )
    .ok()?;
    Some(WireResponse::ordinary(OutgoingMessage::Event(frame)))
}
