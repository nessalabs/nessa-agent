//! A person a share lets use a chat (enterprise phase 8B,
//! `docs/state/services/auth/auth-resource-shares.md`).
//!
//! One question decides every effect such a person has: Cedar's
//! `conversation.drive` (or `conversation.comment`), asked with the share
//! rows, the person's teams and the clock read at that moment, and the
//! credential the chat's agent runs on. It is asked under the registry's
//! steady side and then the share guard's read side, and the effect it
//! admits starts before both are let go. Every share write takes the guard's
//! write side, and a member change the registry's write side, so neither
//! lands between a check and what it admitted.
//!
//! ```text
//! send ──▶ command_standing ─ owner? ─▶ owner turn
//!                 └─ drive through a share ─▶ Initiation::shared(person)
//!                                               │
//! submit ─▶ admit_shared_turn (Ask mode, Claude/Codex, no native hooks, drive now)
//!   └─▶ saved as checked ─▶ settle_shared_turns asks again after the save
//! tool call ─▶ hook ─▶ shared_call (steady + guard + drive) ─ refused ─▶ end the turn
//! share write ─▶ guard write ─▶ change ─▶ stop every shared turn nothing lets run
//! end time / registry change ─▶ settle_shared_turns ─▶ stop and withdraw its asks
//! ```
use super::super::tools::agent_tools::AnswerState;
use super::super::{
    load_conversation, AccessAsk, AccessDecision, AccessDenial, ConversationCaller,
    ConversationError, ConversationService, LiveConversation,
};
use crate::application::{AccessAction, DriveAuthority, DriveToolAuditRecord, RequestShape};
use crate::domain::{Conversation, ConversationRefusal};
use crate::timer::clock;
use nessa_agent_domain::agent_execution::executions::{
    ExecutionId, Initiation, Initiator, InvocationStage, SharedInitiator,
};
use nessa_agent_ports::agent_execution::agents::AttachmentPhase;
use nessa_agent_ports::agent_execution::permissions::ActionContext;
use nessa_agent_ports::agent_execution::providers::ApprovalMode as ProviderApprovalMode;
use nessa_agent_ports::agent_execution::sessions::NoteDelivery;
use nessa_auth::application::credential_admin::AuthRevisionSource;
use nessa_auth::application::ports::RegistryFence;
use nessa_auth::application::resource_shares::{ShareRows, SharedKind, SharedResource};
use nessa_auth::domain::PrincipalId;
use nessa_conversation_core::ConversationId;
use std::sync::{Arc, Weak};
use std::time::Duration;

/// What a person asks to do with a chat a share reaches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SharedUse {
    /// Start, steer or stop turns, and answer what they ask.
    Drive,
    /// Leave a note.
    Comment,
}

impl SharedUse {
    fn action(self) -> AccessAction {
        match self {
            Self::Drive => AccessAction::Drive,
            Self::Comment => AccessAction::Comment,
        }
    }
}

/// Who a command acts as on a chat.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommandStanding {
    /// Someone the policy lets act on it: the owner, or someone in the team
    /// that owns it.
    Owner,
    /// A person a share lets use it. The chat stays its owner's, so it is
    /// opened as `acting`, the person who acts for it with no request in
    /// hand (`ConversationCaller::owner_of`); what the person does is saved
    /// as theirs.
    Shared {
        person: SharedInitiator,
        acting: PrincipalId,
    },
}

impl CommandStanding {
    /// What `caller`, acting for themselves, opens the chat as, and how what
    /// they send is saved: the one place a person's standing becomes the
    /// identity a command runs under. A shared person opens it as the owner
    /// and stays on the caller as the one its questions are for.
    pub fn opened(&self, caller: ConversationCaller) -> (ConversationCaller, Initiation) {
        match self {
            Self::Owner => (caller, Initiation::owner()),
            Self::Shared { person, acting } => (
                ConversationCaller {
                    person: Some(caller.principal_id.clone()),
                    principal_id: acting.clone(),
                    ..caller
                },
                Initiation::shared(person.clone()),
            ),
        }
    }
}

/// Why a command through a share was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SharedRefusal {
    /// Nothing lets the person see the chat.
    NotFound,
    /// The chat was deleted.
    Deleted,
    CommentOnly,
    /// The person may read it, and nothing lets them do this.
    Forbidden,
    /// The policy or a store could not answer.
    Unavailable,
}

/// One tool call of a turn a share started, as its decision is recorded:
/// the turn when the caller knows it, the call's id and the tool.
#[derive(Clone, Copy)]
pub(in crate::application::service) struct SharedToolCall<'a> {
    pub(in crate::application::service) turn: Option<&'a str>,
    pub(in crate::application::service) call: &'a str,
    pub(in crate::application::service) tool: &'a str,
}

/// What Cedar said about one shared use, and the policies that decided it.
struct SharedDecision {
    allowed: bool,
    policies: Vec<String>,
}

/// The share rows held still under a registry hold the caller already took.
pub struct SharesSteady {
    _shares: tokio::sync::OwnedRwLockReadGuard<()>,
}

/// The registry alone held still, for a caller that takes more locks
/// before the share rows: the registry, then owner moves, then the rows.
pub struct RegistrySteady {
    _registry: Option<Box<dyn Send>>,
}

/// The registry and the share rows held still for one check and the effect
/// it admits. Dropped, both may change again.
pub struct SharedSteady {
    _shares: tokio::sync::OwnedRwLockReadGuard<()>,
    _registry: Option<Box<dyn Send>>,
}

/// How long the settling task waits at most between two looks. It is woken
/// sooner by a shared turn starting, a share write, the registry changing
/// and the earliest end time the turns rest on; this bounds a wake that was
/// missed, such as the registry's notice failing to subscribe.
const SETTLE_AT_MOST: Duration = Duration::from_secs(30);

impl ConversationService {
    /// Bind the registry's fence and its change notice. A second bind is
    /// ignored. Unbound, a check holds only the share guard.
    pub fn bind_shared_use(
        &self,
        fence: Arc<dyn RegistryFence>,
        revisions: Arc<dyn AuthRevisionSource>,
        rows: Arc<dyn ShareRows>,
    ) {
        if self.inner.sharing.registry_fence.set(fence).is_err() {
            return;
        }
        let _ = self.inner.sharing.share_rows.set(rows);
        let wake = Arc::downgrade(&self.inner.sharing.shared_turns);
        match revisions.subscribe() {
            // A thread of its own, not the runtime's blocking pool: the
            // runtime waits for its blocking tasks when it shuts down, and
            // this one waits on the registry for as long as the registry
            // lives. It ends with the registry or with the service.
            Ok(notices) => {
                let spawned = std::thread::Builder::new()
                    .name("share-notices".into())
                    .spawn(move || {
                        while notices.recv().is_ok() {
                            let Some(wake) = wake.upgrade() else {
                                return;
                            };
                            wake.notify_one();
                        }
                    });
                if let Err(error) = spawned {
                    tracing::warn!(?error, "the registry's change notice could not be followed");
                }
            }
            Err(error) => {
                tracing::warn!(
                    ?error,
                    "the registry's change notice could not be subscribed"
                );
            }
        }
        let service = Arc::downgrade(&self.inner);
        tokio::spawn(settle_shared_turns(service));
    }

    /// Hold the registry still, then the share rows, in that order: a team
    /// share's write holds the registry before it takes the guard's write
    /// side, so the same order here never waits on it the other way round.
    pub async fn shared_steady(&self) -> Result<SharedSteady, ConversationError> {
        let RegistrySteady {
            _registry: registry,
        } = self.registry_steady().await?;
        let shares = Arc::clone(&self.inner.sharing.share_guard)
            .read_owned()
            .await;
        Ok(SharedSteady {
            _shares: shares,
            _registry: registry,
        })
    }

    /// The registry fence alone held still: the first of the registry,
    /// owner moves and the share rows, in the order every path takes them.
    pub async fn registry_steady(&self) -> Result<RegistrySteady, ConversationError> {
        let registry = match self.inner.sharing.registry_fence.get() {
            Some(fence) => Some(
                fence
                    .steady()
                    .await
                    .map_err(|_| ConversationError::Unavailable)?,
            ),
            None => None,
        };
        Ok(RegistrySteady {
            _registry: registry,
        })
    }

    /// The share rows alone held still, for a caller that already holds the
    /// registry (its admission hold): the registry is taken before the
    /// guard, as [`Self::shared_steady`] takes them.
    pub async fn shares_steady(&self) -> SharesSteady {
        SharesSteady {
            _shares: Arc::clone(&self.inner.sharing.share_guard)
                .read_owned()
                .await,
        }
    }

    /// Whether a share lets `person` take `use` on `record` as `request`
    /// carries. The caller holds [`Self::shared_steady`] or the guard's
    /// write side.
    fn shares_allow(
        &self,
        record: &Conversation,
        person: &PrincipalId,
        r#use: SharedUse,
        request: RequestShape<'_>,
    ) -> Result<bool, ConversationError> {
        self.shares_decide(record, person, r#use, request)
            .map(|decided| decided.allowed)
    }

    /// What Cedar decides now on `person` taking `use` on `record` as
    /// `request` carries, with the policies that decided it, for a decision
    /// that is recorded.
    fn shares_decide(
        &self,
        record: &Conversation,
        person: &PrincipalId,
        r#use: SharedUse,
        request: RequestShape<'_>,
    ) -> Result<SharedDecision, ConversationError> {
        let mut ask = AccessAsk::person(r#use.action(), record, record.organization(), person);
        ask.request = request;
        match self.inner.access_policy.evaluate(&ask) {
            AccessDecision::Allow { policies } => Ok(SharedDecision {
                allowed: true,
                policies,
            }),
            AccessDecision::Deny(AccessDenial::Unavailable) => Err(ConversationError::Metadata),
            AccessDecision::Deny(AccessDenial::Forbidden { policies }) => Ok(SharedDecision {
                allowed: false,
                policies,
            }),
            AccessDecision::Deny(AccessDenial::NotPermitted) => Ok(SharedDecision {
                allowed: false,
                policies: Vec::new(),
            }),
        }
    }

    /// Who `caller` acts as for a command on `id` that is `use`, carrying
    /// `request`: the owner when the policy lets them act on it, a shared
    /// person when a share lets them use it, and otherwise refused.
    ///
    /// # Errors
    /// [`SharedRefusal`], as the gateway tells it.
    pub async fn command_standing(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
        r#use: SharedUse,
        request: RequestShape<'_>,
    ) -> Result<CommandStanding, SharedRefusal> {
        let unavailable = |_| SharedRefusal::Unavailable;
        caller.actor().map_err(|_| SharedRefusal::NotFound)?;
        let record = load_conversation(self.inner.metadata.as_ref(), id)
            .await
            .map_err(unavailable)?
            .ok_or(SharedRefusal::NotFound)?;
        match self.access().admit(&record, caller) {
            Ok(()) => return Ok(CommandStanding::Owner),
            Err(ConversationRefusal::Deleted) => return Err(SharedRefusal::Deleted),
            Err(ConversationRefusal::Unavailable) => return Err(SharedRefusal::Unavailable),
            Err(ConversationRefusal::NotFound) => {}
        }
        if !self
            .shares_allow(&record, &caller.principal_id, r#use, request)
            .map_err(unavailable)?
        {
            return Err(match self.access().admit_reader(&record, caller) {
                Ok(()) => {
                    if r#use == SharedUse::Drive
                        && self
                            .is_comment_only_share(&record, &caller.principal_id)
                            .map_err(unavailable)?
                    {
                        SharedRefusal::CommentOnly
                    } else {
                        SharedRefusal::Forbidden
                    }
                }
                Err(ConversationRefusal::Deleted) => SharedRefusal::Deleted,
                Err(ConversationRefusal::Unavailable) => SharedRefusal::Unavailable,
                Err(ConversationRefusal::NotFound) => SharedRefusal::NotFound,
            });
        }
        let acting = ConversationCaller::owner_of(&record, "share", "share")
            .map_err(|_| SharedRefusal::NotFound)?
            .principal_id;
        let person = SharedInitiator::new(caller.principal_id.as_str())
            .map_err(|_| SharedRefusal::NotFound)?;
        Ok(CommandStanding::Shared { person, acting })
    }

    fn is_comment_only_share(
        &self,
        record: &Conversation,
        person: &PrincipalId,
    ) -> Result<bool, ConversationError> {
        if !self.shares_allow(record, person, SharedUse::Comment, RequestShape::default())? {
            return Ok(false);
        }
        let ask = AccessAsk::person(
            AccessAction::ShareDrive,
            record,
            record.organization(),
            person,
        );
        match self.inner.access_policy.evaluate(&ask) {
            AccessDecision::Allow { .. } => Ok(false),
            AccessDecision::Deny(AccessDenial::Unavailable) => Err(ConversationError::Metadata),
            AccessDecision::Deny(AccessDenial::Forbidden { .. } | AccessDenial::NotPermitted) => {
                Ok(true)
            }
        }
    }

    /// The principal a chat opens as for a command a share admitted: its
    /// owner's.
    ///
    /// # Errors
    /// `NotFound` for a chat with no owner a command can act as.
    pub async fn owner_principal(
        &self,
        id: &ConversationId,
    ) -> Result<PrincipalId, ConversationError> {
        let record = load_conversation(self.inner.metadata.as_ref(), id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        Ok(ConversationCaller::owner_of(&record, "share", "share")?.principal_id)
    }

    /// Whether the tool call `call` in `person`'s turn on `id` may
    /// start now, asked under the registry and the share guard. The decision,
    /// with the policies that decided it, is committed to the Drive tool
    /// audit before it is answered; one that cannot be recorded is an error,
    /// so the call is refused. The guard is let go when the answer returns:
    /// what it admits is the call the agent asked about, which starts as the
    /// answer reaches it.
    pub(in crate::application::service) async fn shared_call(
        &self,
        id: &ConversationId,
        person: &str,
        call: SharedToolCall<'_>,
    ) -> Result<bool, ConversationError> {
        let audit = self
            .inner
            .drive
            .get()
            .map(|drive| Arc::clone(&drive.audit))
            .ok_or(ConversationError::Audit)?;
        let _steady = self.shared_steady().await?;
        let record = load_conversation(self.inner.metadata.as_ref(), id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        let principal = PrincipalId::new(person).map_err(|_| ConversationError::InvalidInput)?;
        let decided = self.shares_decide(
            &record,
            &principal,
            SharedUse::Drive,
            RequestShape::default(),
        )?;
        audit
            .record(DriveToolAuditRecord {
                conversation_id: id.clone(),
                turn: call.turn.map(str::to_owned),
                call: call.call.to_owned(),
                initiator_principal_id: person.to_owned(),
                initiator_surface_id: "share".to_owned(),
                authority: DriveAuthority::Share,
                tool: call.tool.to_owned(),
                allowed: decided.allowed,
                rules: decided.policies,
                reason: (!decided.allowed).then(|| {
                    "nothing shared with this person lets them use this conversation".to_owned()
                }),
            })
            .await?;
        Ok(decided.allowed)
    }

    /// The hold a command's effect runs under when a share admitted its
    /// caller (`caller.person`): the registry and the share guard, taken and
    /// asked again here, and kept until the effect is applied, so a revoke
    /// lands before the check or after the effect. `None` for anyone else,
    /// whose access the chat's own admission already decided.
    ///
    /// # Errors
    /// `Revoked` when no share lets the person use the chat any more.
    pub(in crate::application::service) async fn shared_effect(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<Option<SharedSteady>, ConversationError> {
        let Some(person) = &caller.person else {
            return Ok(None);
        };
        let steady = self.shared_steady().await?;
        let record = load_conversation(self.inner.metadata.as_ref(), id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        if self.shares_allow(&record, person, SharedUse::Drive, RequestShape::default())? {
            Ok(Some(steady))
        } else {
            Err(ConversationError::Revoked)
        }
    }

    /// Where a note from `author` goes, decided under the registry and the
    /// share guard; the returned hold keeps both still until the note is
    /// written, so a revoke lands before the check or after the note. A
    /// person a share admitted leaves one only while a share still lets them
    /// comment, and it reaches the agent only while one lets them use the
    /// chat; anyone else's note goes as asked. A retry of a request already
    /// saved (`first`, the delivery it was saved with) keeps that delivery
    /// whatever the share allows now, so it answers its first note rather
    /// than conflicting with it; the share is still asked whether the person
    /// may comment.
    ///
    /// # Errors
    /// `Revoked` when no share lets the person comment any more.
    pub(in crate::application::service) async fn shared_note(
        &self,
        id: &ConversationId,
        author: &Initiator,
        delivery: NoteDelivery,
        first: Option<NoteDelivery>,
    ) -> Result<(Option<SharedSteady>, NoteDelivery), ConversationError> {
        let Initiator::Shared(person) = author else {
            return Ok((None, delivery));
        };
        let steady = self.shared_steady().await?;
        let record = load_conversation(self.inner.metadata.as_ref(), id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        let person =
            PrincipalId::new(person.person()).map_err(|_| ConversationError::InvalidInput)?;
        if !self.shares_allow(
            &record,
            &person,
            SharedUse::Comment,
            RequestShape::default(),
        )? {
            return Err(ConversationError::Revoked);
        }
        let delivery = match (first, delivery) {
            (Some(first), asked)
                if first == asked
                    || (asked == NoteDelivery::NextTurn && first == NoteDelivery::RecordOnly) =>
            {
                first
            }
            (_, NoteDelivery::NextTurn)
                if !self.shares_allow(
                    &record,
                    &person,
                    SharedUse::Drive,
                    RequestShape::default(),
                )? =>
            {
                NoteDelivery::RecordOnly
            }
            (_, delivery) => delivery,
        };
        Ok((Some(steady), delivery))
    }

    /// Whether a shared person's turn may be admitted on `live`: only where
    /// every call it makes is asked about, so the share is asked again at
    /// each one, and only while a share lets the person use the chat with
    /// what the message carries.
    pub(in crate::application::service) async fn admit_shared_turn(
        &self,
        live: &LiveConversation,
        id: &ConversationId,
        person: &SharedInitiator,
        non_default_mode: bool,
        request: RequestShape<'_>,
    ) -> Result<(), ConversationError> {
        if live.tool_source.is_none() || non_default_mode {
            return Err(ConversationError::DrivePolicyUnenforceable);
        }
        let _ = live.join_attachment_owner().await;
        if live.agent.attachment_status().phase() != AttachmentPhase::Attached
            || live.agent.approval_mode() != Some(ProviderApprovalMode::Ask)
        {
            return Err(ConversationError::DrivePolicyUnenforceable);
        }
        let _steady = self.shared_steady().await?;
        let record = load_conversation(self.inner.metadata.as_ref(), id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        let person =
            PrincipalId::new(person.person()).map_err(|_| ConversationError::InvalidInput)?;
        if self.shares_allow(&record, &person, SharedUse::Drive, request)? {
            Ok(())
        } else {
            Err(ConversationError::Revoked)
        }
    }

    /// Wake the settling task: a shared turn was saved, or a share changed.
    pub(in crate::application::service) fn shared_turns_changed(&self) {
        self.inner.sharing.shared_turns.notify_one();
    }

    pub(in crate::application::service) async fn review_is_for(
        &self,
        id: &ConversationId,
        live: &LiveConversation,
        execution: &ExecutionId,
        caller: &ConversationCaller,
    ) -> Result<bool, ConversationError> {
        let shared_turn = live
            .agent
            .session_manager()
            .snapshot()
            .await
            .is_some_and(|snapshot| {
                snapshot.invocations.iter().any(|invocation| {
                    &invocation.request.execution_id == execution
                        && matches!(invocation.initiation.initiator(), Initiator::Shared(_))
                })
            });
        if !shared_turn && caller.person.is_none() {
            return Ok(true);
        }
        Ok(self
            .live_asked_of(id, live, execution, caller)
            .await?
            .is_some())
    }

    /// Stop every turn a share started, on every chat open here, that no
    /// share lets its person use any more, and withdraw what it asked them.
    /// The caller holds the guard's write side (a share write) or
    /// [`Self::shared_steady`] is taken here.
    pub(in crate::application::service) async fn stop_unshared_turns(&self, guarded: bool) {
        let ids: Vec<ConversationId> = self
            .inner
            .conversations
            .lock()
            .await
            .keys()
            .cloned()
            .collect();
        for id in ids {
            let Some(live) = self.live(&id).await else {
                continue;
            };
            let Some(snapshot) = live.agent.session_manager().snapshot().await else {
                continue;
            };
            let turns: Vec<(ExecutionId, String)> = snapshot
                .invocations
                .iter()
                .filter(|invocation| {
                    invocation.result.is_none()
                        && !invocation.scheduling.last().is_some_and(|event| {
                            matches!(
                                event.stage,
                                InvocationStage::Settled | InvocationStage::Cancelled
                            )
                        })
                })
                .filter_map(|invocation| match invocation.initiation.initiator() {
                    Initiator::Shared(person) => Some((
                        invocation.request.execution_id.clone(),
                        person.person().to_owned(),
                    )),
                    _ => None,
                })
                .collect();
            if turns.is_empty() {
                continue;
            }
            let Ok(Some(record)) = load_conversation(self.inner.metadata.as_ref(), &id).await
            else {
                continue;
            };
            for (turn, person) in turns {
                let allowed = match PrincipalId::new(&person) {
                    Ok(person) => {
                        let decided = if guarded {
                            self.shares_allow(
                                &record,
                                &person,
                                SharedUse::Drive,
                                RequestShape::default(),
                            )
                        } else {
                            match self.shared_steady().await {
                                Ok(_steady) => self.shares_allow(
                                    &record,
                                    &person,
                                    SharedUse::Drive,
                                    RequestShape::default(),
                                ),
                                Err(error) => Err(error),
                            }
                        };
                        match decided {
                            Ok(allowed) => allowed,
                            // Not known now: asked again at the next call
                            // and the next wake.
                            Err(_) => continue,
                        }
                    }
                    Err(_) => false,
                };
                if !allowed {
                    self.end_shared_turn(&id, &live, turn).await;
                }
            }
        }
        self.withdraw_unanswerable_asks(guarded).await;
    }

    /// Withdraw every waiting question its person can no longer answer, read
    /// from the stored decisions rather than the running turns: an
    /// `ask_owner` question stays open after the turn that asked it ends, and
    /// on a chat no longer open here. A question of someone the policy lets
    /// act on the chat is theirs to answer and is left. One that cannot be
    /// decided now is asked again at the next wake.
    async fn withdraw_unanswerable_asks(&self, guarded: bool) {
        let waiting = match self.inner.summaries.asks_waiting().await {
            Ok(waiting) => waiting,
            Err(error) => {
                tracing::warn!(?error, "the waiting questions could not be read");
                return;
            }
        };
        for (id, person) in waiting {
            let Ok(Some(record)) = load_conversation(self.inner.metadata.as_ref(), &id).await
            else {
                continue;
            };
            let asked = ConversationCaller {
                organization_id: record.organization().clone(),
                principal_id: person.clone(),
                surface_id: "share".to_owned(),
                action_id: "share-settle".to_owned(),
                person: None,
            };
            let answerable = {
                let _steady = if guarded {
                    None
                } else {
                    match self.shared_steady().await {
                        Ok(steady) => Some(steady),
                        Err(_) => continue,
                    }
                };
                if self.access().admit(&record, &asked).is_ok() {
                    continue;
                }
                self.access()
                    .asked_of(&record, Some(person.as_str()), &asked)
                    .map(|proof| proof.is_some())
            };
            match answerable {
                Ok(true) | Err(_) => {}
                Ok(false) => {
                    if let Err(error) = self.withdraw_asks_of(&id, person.as_str()).await {
                        tracing::warn!(%id, ?error, "a shared question could not be withdrawn");
                    }
                }
            }
        }
    }

    /// End `turn` on `live`: withdrawn while queued, cancelled while
    /// running. What it asked is withdrawn by the settle pass that follows
    /// ([`Self::withdraw_unanswerable_asks`]).
    async fn end_shared_turn(
        &self,
        id: &ConversationId,
        live: &LiveConversation,
        turn: ExecutionId,
    ) {
        let Ok(actor) = ActionContext::new(
            "gateway",
            "share_ended",
            format!("share-ended-{}", turn.as_str()),
        ) else {
            return;
        };
        if live
            .agent
            .queued_ids()
            .await
            .iter()
            .any(|queued| queued == &turn)
        {
            if let Err(error) = live.agent.remove_queued(turn.clone(), actor.clone()).await {
                tracing::warn!(%id, ?error, "a queued shared turn could not be withdrawn");
            }
        } else if live.agent.active_execution_id().as_ref() == Some(&turn) {
            if let Err(error) = live.agent.cancel_turn(turn.clone()).await {
                tracing::warn!(%id, error = ?error.into_parts().0, "a shared turn could not be stopped");
            }
        }
        self.inner.live_changes.publish(id);
        self.turns_ended(id);
    }

    /// Take down what the chat's agents asked `person` and is still
    /// waiting: they can no longer answer it. Written as every summary is,
    /// under the summary lock.
    pub(in crate::application::service) async fn withdraw_asks_of(
        &self,
        id: &ConversationId,
        person: &str,
    ) -> Result<(), ConversationError> {
        let _writes = self.inner.records.summary_writes().lock(id).await;
        let Some(summary) = self.inner.summaries.load(id).await? else {
            return Ok(());
        };
        let Some(ask) = summary
            .ask()
            .filter(|ask| ask.asked_of.as_deref() == Some(person))
            .cloned()
        else {
            return Ok(());
        };
        match self.recover_answer(id, Some(&summary), &_writes).await? {
            AnswerState::Waiting => {}
            AnswerState::Answered => return Ok(()),
            AnswerState::Unconfirmed => return Err(ConversationError::Unavailable),
        }
        let next = summary.withdrawing(&ask.ask_id, self.inner.clock.unix_milliseconds());
        let settled = next.settled().cloned();
        let project_id = self.project_id_of(id).await?;
        self.inner
            .summaries
            .record(id, next, &project_id, None)
            .await?;
        self.inner.live_changes.publish(id);
        if let Some(settled) = settled {
            self.decision_traces()
                .settled(&self.telemetry(), id, &settled);
            self.on_rule_question_settled(id, &project_id, &settled, None)
                .await;
            self.after_ask_settled(id, &settled);
        }
        Ok(())
    }

    /// The earliest end time, after now, of the share rows that reach a chat
    /// open here with a turn a share started. `None` when no such row ends.
    async fn next_share_end(&self) -> Option<u64> {
        let rows = self.inner.sharing.share_rows.get()?;
        let now = self.inner.clock.unix_milliseconds();
        let ids: Vec<ConversationId> = self
            .inner
            .conversations
            .lock()
            .await
            .keys()
            .cloned()
            .collect();
        let mut earliest: Option<u64> = None;
        for id in ids {
            let Some(live) = self.live(&id).await else {
                continue;
            };
            let Some(snapshot) = live.agent.session_manager().snapshot().await else {
                continue;
            };
            let shared = snapshot.invocations.iter().any(|invocation| {
                invocation.result.is_none()
                    && matches!(invocation.initiation.initiator(), Initiator::Shared(_))
            });
            if !shared {
                continue;
            }
            let Ok(Some(record)) = load_conversation(self.inner.metadata.as_ref(), &id).await
            else {
                continue;
            };
            let id = id.to_string();
            let Ok(reaching) = rows.reaching(
                record.organization(),
                SharedResource {
                    kind: SharedKind::Conversation,
                    id: &id,
                },
            ) else {
                continue;
            };
            for ends in reaching.iter().filter_map(|row| row.ends_at_ms) {
                if ends > now && earliest.is_none_or(|earliest| ends < earliest) {
                    earliest = Some(ends);
                }
            }
        }
        earliest
    }
}

/// The hook's way back to the service, on the hook's own blocking thread.
pub(in crate::application::service) struct ServiceSharedCalls {
    service: Weak<super::super::Inner>,
    runtime: tokio::runtime::Handle,
}

impl ServiceSharedCalls {
    pub(in crate::application::service) fn new(service: Weak<super::super::Inner>) -> Self {
        Self {
            service,
            runtime: tokio::runtime::Handle::current(),
        }
    }
}

impl crate::application::drive_tools::SharedCalls for ServiceSharedCalls {
    fn allowed(
        &self,
        conversation: &str,
        person: &str,
        call: &str,
        tool: &str,
    ) -> Result<bool, ()> {
        let inner = self.service.upgrade().ok_or(())?;
        let service = ConversationService { inner };
        let id = ConversationId::new(conversation).map_err(|_| ())?;
        self.runtime
            .block_on(service.shared_call(
                &id,
                person,
                SharedToolCall {
                    turn: None,
                    call,
                    tool,
                },
            ))
            .map_err(|_| ())
    }
}

/// Ask every turn a share started again whenever something it rests on may
/// have moved: a shared turn saved, a share written, the registry changed,
/// or the earliest end time a turn rests on passed. Ends with the service.
async fn settle_shared_turns(service: Weak<super::super::Inner>) {
    loop {
        let Some(inner) = service.upgrade() else {
            return;
        };
        let current = ConversationService { inner };
        current.stop_unshared_turns(false).await;
        let wait = match current.next_share_end().await {
            Some(ends) => Duration::from_millis(
                ends.saturating_sub(current.inner.clock.unix_milliseconds())
                    .saturating_add(1),
            )
            .min(SETTLE_AT_MOST),
            None => SETTLE_AT_MOST,
        };
        let wake = Arc::clone(&current.inner.sharing.shared_turns);
        drop(current);
        tokio::select! {
            () = wake.notified() => {}
            () = clock::sleep(wait) => {}
        }
    }
}
