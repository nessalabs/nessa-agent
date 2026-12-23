use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use nessa_auth::application::ports::AccessError;
use nessa_auth::application::session::{AuthenticatedSession, ReadCurrentSession};
use nessa_contract_desk::events::BROWSER_AGENT;
use nessa_contract_desk::shapes::BrowserAgentChanged;
use nessa_contract_sessions::shapes::{
    PermissionReviewNotice, PermissionReviewWaiting, RuleChanged,
};
use nessa_product_values::shapes::SessionCloseReason;
use nessa_protocol::protocol::{RequestFrame, MAX_PAYLOAD_BYTES};
use tokio::sync::{mpsc, watch, Semaphore};

use super::standing::{close_reason, current_session_now};
use super::writer::{QueuedResponse, WireResponse};
use crate::conversation::application::{
    AccessDecision, ReviewBoard, ReviewNoticeAuditFailure, ReviewNoticeClaim, WindowCommand,
};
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
            name: BROWSER_AGENT,
            payload: agent_tabs(BrowserAgentChanged {
                tab: signal.tab.clone(),
                active: signal.active,
                reset: signal.reset,
                tabs: signal.tabs.clone(),
            }),
        },
        _slot: Arc::new(permit),
        _record_work: None,
        _mount: None,
    };
    send.send(queued).await.is_ok()
}

fn agent_tabs(changed: BrowserAgentChanged) -> Box<serde_json::Value> {
    Box::new(serde_json::to_value(changed).expect("strings and flags are always JSON"))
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
                name: BROWSER_AGENT,
                payload: agent_tabs(BrowserAgentChanged {
                    tab: String::new(),
                    active: false,
                    reset: true,
                    tabs: Vec::new(),
                }),
            },
            _slot: Arc::new(permit),
            _record_work: None,
            _mount: None,
        });
    }
}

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
        method: nessa_contract_sessions::methods::names::PROJECT_RULES.to_owned(),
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

pub(super) async fn forward_terminal_signals(
    mut signals: crate::terminal::TerminalSignals,
    hub: Arc<crate::terminal::TerminalHub>,
    owner: crate::terminal::TerminalOwner,
    send: mpsc::Sender<QueuedResponse>,
    slots: Arc<Semaphore>,
) {
    use crate::terminal::TerminalSignal;
    use nessa_contract_desk::shapes::{TerminalListed, TerminalOutput};
    while let Some(signal) = signals.recv().await {
        let (name, payload) = match signal {
            TerminalSignal::Output {
                terminal_id,
                view_id,
                message,
            } => (
                nessa_contract_desk::events::TERMINAL_OUTPUT,
                serde_json::to_value(TerminalOutput {
                    terminal_id,
                    view_id,
                    message,
                }),
            ),
            TerminalSignal::Listed => (
                nessa_contract_desk::events::TERMINAL_LISTED,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ReviewNoticePublicationFailure {
    Audit(ReviewNoticeAuditFailure),
    Authority(AccessError),
    Unstable(SpentSelectionPasses),
}

pub(super) const MAX_SELECTION_PASSES: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SelectionDiscard {
    MixedAuthorityRevisions,
    AuthorityMoved,
    ClaimsDisagreed,
    ClaimChanged,
    VisibilityMoved,
}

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
    let mut passes = SpentSelectionPasses::default();
    'snapshots: loop {
        if passes.exhausted() {
            return Err(ReviewNoticePublicationFailure::Unstable(passes));
        }
        let (generation, reviews) = board.current();
        let visibility = board.visibility();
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
                let board_moved = current.revision == revision
                    && board.visibility() == visibility
                    && generation != u64::MAX
                    && visibility != u64::MAX;
                if !board_moved {
                    passes.discard(SelectionDiscard::VisibilityMoved);
                    continue 'snapshots;
                }
                let (_, waiting) = board.current();
                visible.retain(|review| waiting.contains(review));
            }
        }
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

pub(super) async fn review_title(
    state: &ProductRouteState,
    conversation_id: &str,
) -> Option<String> {
    let conversations = state.conversation.service.as_ref()?;
    let id = crate::product::conversation::conversation_id(conversation_id).ok()?;
    conversations.title(&id).await
}

pub(super) const REVIEW_FRAME_ROOM: usize = 512;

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
