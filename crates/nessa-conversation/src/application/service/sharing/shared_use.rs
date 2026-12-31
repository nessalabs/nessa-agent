use super::super::tools::agent_tools::AnswerState;
use super::super::{
    answers_any_review, is_of_a_guest, load_conversation, AccessAsk, AccessDecision, AccessDenial,
    ConversationCaller, ConversationError, ConversationService, LiveConversation,
};
use crate::application::{AccessAction, DriveAuthority, DriveToolAuditRecord, RequestShape};
use crate::domain::{Conversation, ConversationRefusal};
use crate::timer::clock;
use nessa_agent_domain::agent_execution::executions::{
    ExecutionId, Initiation, Initiator, InvocationStage, SharedInitiator,
};
use nessa_agent_engine::handles::{Phase, StopError};
use nessa_agent_ports::agent_execution::permissions::ActionContext;
use nessa_agent_ports::agent_execution::providers::ApprovalMode as ProviderApprovalMode;
use nessa_agent_ports::agent_execution::sessions::NoteDelivery;
use nessa_auth_ports::{
    application::{
        credential_admin::AuthRevisionSource,
        resource_shares::{SharedKind, SharedResource},
    },
    domain::PrincipalId,
};
use nessa_conversation_core::ConversationId;
use std::sync::Arc;
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SharedUse {
    Drive,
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommandStanding {
    Owner,
    Shared {
        person: SharedInitiator,
        acting: PrincipalId,
    },
}

impl CommandStanding {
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SharedRefusal {
    NotFound,
    Deleted,
    CommentOnly,
    Forbidden,
    Unavailable,
}

#[derive(Clone, Copy)]
pub(in crate::application::service) struct SharedToolCall<'a> {
    pub(in crate::application::service) turn: Option<&'a str>,
    pub(in crate::application::service) call: &'a str,
    pub(in crate::application::service) tool: &'a str,
}

struct SharedDecision {
    allowed: bool,
    policies: Vec<String>,
}

pub struct SharesSteady {
    _shares: tokio::sync::OwnedRwLockReadGuard<()>,
}

pub struct RegistrySteady {
    _registry: Option<Box<dyn Send>>,
}

pub struct SharedSteady {
    _shares: tokio::sync::OwnedRwLockReadGuard<()>,
    _registry: Option<Box<dyn Send>>,
}

const SETTLE_AT_MOST: Duration = Duration::from_secs(30);

pub(super) fn follow_auth_revisions(
    shared_turns: &Arc<tokio::sync::Notify>,
    revisions: &dyn AuthRevisionSource,
) {
    let wake = Arc::downgrade(shared_turns);
    match revisions.subscribe() {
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
}

impl ConversationService {
    pub(in crate::application::service) fn start_shared_use_settler(&self) {
        let service = self.downgrade();
        self.spawn_task(settle_shared_turns(service));
    }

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

    pub async fn registry_steady(&self) -> Result<RegistrySteady, ConversationError> {
        let registry = match self.inner.sharing.registry_fence.as_ref() {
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

    pub async fn shares_steady(&self) -> SharesSteady {
        SharesSteady {
            _shares: Arc::clone(&self.inner.sharing.share_guard)
                .read_owned()
                .await,
        }
    }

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

    pub async fn owner_principal(
        &self,
        id: &ConversationId,
    ) -> Result<PrincipalId, ConversationError> {
        let record = load_conversation(self.inner.metadata.as_ref(), id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        Ok(ConversationCaller::owner_of(&record, "share", "share")?.principal_id)
    }

    pub(in crate::application::service) async fn shared_call(
        &self,
        id: &ConversationId,
        person: &str,
        call: SharedToolCall<'_>,
    ) -> Result<bool, ConversationError> {
        let audit = self
            .inner
            .drive
            .as_ref()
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
        if live.agent.state().phase() != Phase::Ready
            || live.agent.settings().approval_mode() != Some(ProviderApprovalMode::Ask)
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
            .session()
            .snapshot()
            .await
            .is_some_and(|snapshot| {
                snapshot.invocations.iter().any(|invocation| {
                    &invocation.request.execution_id == execution && is_of_a_guest(invocation)
                })
            });
        if answers_any_review(caller, shared_turn) {
            return Ok(true);
        }
        Ok(self
            .live_asked_of(id, live, execution, caller)
            .await?
            .is_some())
    }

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
            let Some(snapshot) = live.agent.session().snapshot().await else {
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
        if let Some(turn) = live.agent.acting_as(actor.into()).turn(turn.as_str()).await {
            match turn.stop().await {
                Ok(_) | Err(StopError::Ended) => {}
                Err(error) => tracing::warn!(%id, %error, "a shared turn could not be stopped"),
            }
        }
        self.inner.live_changes.publish(id);
        self.turns_ended(id);
    }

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

    pub(in crate::application::service) fn shared_with_people(
        &self,
        record: &Conversation,
    ) -> Result<bool, ConversationError> {
        let Some(rows) = self.inner.sharing.share_rows.as_ref() else {
            return Ok(true);
        };
        let id = record.id().to_string();
        let reaching = rows.reaching(
            record.organization(),
            SharedResource {
                kind: SharedKind::Conversation,
                id: &id,
            },
        );
        let now = self.inner.clock.unix_milliseconds();
        let reaching = reaching.map_err(|_| ConversationError::Unavailable)?;
        Ok(reaching
            .iter()
            .any(|row| row.ends_at_ms.is_none_or(|ends| now < ends)))
    }

    async fn next_share_end(&self) -> Option<u64> {
        let rows = self.inner.sharing.share_rows.as_ref()?;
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
            let Some(snapshot) = live.agent.session().snapshot().await else {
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

pub(in crate::application::service) struct ServiceSharedCalls {
    service: super::super::WeakService,
    runtime: tokio::runtime::Handle,
}

impl ServiceSharedCalls {
    pub(in crate::application::service) fn new(service: super::super::WeakService) -> Self {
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
        let service = self.service.upgrade().ok_or(())?;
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

async fn settle_shared_turns(service: super::super::WeakService) {
    loop {
        let Some(current) = service.upgrade() else {
            return;
        };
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
