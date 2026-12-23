use std::sync::Arc;

use nessa_auth::application::ports::Clock;

use super::ports::{
    CannotTake, CloudInbox, ExtractedWebhookTurn, HeldInbox, HooksTurnAdmitter, HooksVaultStore,
    NoTurn, SignedWebhook, TurnRequest, WaitingWebhook, WebhookSignatures, WebhookTargetResolver,
};
use crate::nessa_cloud::application::{CloudAudit, CloudAuditEvent, CloudAuditRecord, CloudCaller};
use crate::nessa_cloud::domain::{MAX_EXPIRES_AT_SECONDS, MIN_EXPIRES_AT_SECONDS};
use crate::nessa_cloud::webhooks::domain::{
    Answer, ChosenChat, DeadLetterEntry, DeadLetterHook, DeadLetterReason, Found, HookId,
    HookRecord, HooksState, Place,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RoundEnd {
    NothingLeft,
    Later,
    Pause,
}

struct Later;

#[derive(Default)]
pub(super) struct Remembered {
    confirmed: Option<Place>,
    trying: Option<Trying>,
}

#[derive(Clone, Copy)]
struct Trying {
    order: u64,
    since_seconds: u64,
}

impl Remembered {
    fn tried_since(&mut self, order: u64, now_seconds: u64) -> u64 {
        let first = Trying {
            order,
            since_seconds: now_seconds,
        };
        let trying = self.trying.filter(|trying| trying.order == order);
        self.trying.insert(trying.unwrap_or(first)).since_seconds
    }
}

enum Dealt {
    Started,
    SetAside,
}

const STARTS_IN_ONE_ROUND: usize = 20;

pub(super) struct Round<'a> {
    pub(super) held: &'a HeldInbox,
    pub(super) store: &'a dyn HooksVaultStore,
    pub(super) signatures: &'a dyn WebhookSignatures,
    pub(super) admitter: &'a dyn HooksTurnAdmitter,
    pub(super) resolver: Option<Arc<dyn WebhookTargetResolver>>,
    pub(super) audit: &'a dyn CloudAudit,
    pub(super) clock: &'a dyn Clock,
    pub(super) changes: &'a tokio::sync::Mutex<()>,
}

impl Round<'_> {
    pub(super) async fn run(&self, remembered: &mut Remembered) -> RoundEnd {
        let mut started = 0;
        loop {
            if started >= STARTS_IN_ONE_ROUND {
                return RoundEnd::Pause;
            }
            match self.one_answer(remembered, &mut started).await {
                Ok(true) => {}
                Ok(false) => return RoundEnd::NothingLeft,
                Err(Later) => return RoundEnd::Later,
            }
        }
    }

    async fn one_answer(
        &self,
        remembered: &mut Remembered,
        started: &mut usize,
    ) -> Result<bool, Later> {
        let place = self.state().await?.place;
        let inbox = self.held.inbox.as_ref();
        let waiting = self.during(inbox.take(place.after())).await?;
        let orders: Vec<u64> = waiting.webhooks.iter().map(|one| one.order).collect();
        let answer = Answer {
            inbox: &waiting.inbox,
            orders: &orders,
            last: waiting.last,
            lost_through: waiting.lost_through,
        };
        match place.look_at(answer).map_err(|_| {
            tracing::warn!("the webhook inbox gave an answer with a gap or a repeat in it");
            Later
        })? {
            Found::AnotherInbox(place) => {
                self.change(|state| state.moves_to(place)).await?;
                return Ok(true);
            }
            Found::Missed { place, missed } => {
                let now = self.now_seconds();
                let event = CloudAuditEvent::HookDeliveriesMissed {
                    first: missed.first,
                    through: missed.through,
                };
                self.tells(&waiting.inbox, inbox_itself(), event).await?;
                self.change(|state| state.tells_missing(place, missed, now))
                    .await?;
            }
            Found::Waiting => {}
            Found::NothingMore => {
                self.confirms(&place, &mut remembered.confirmed).await?;
                return Ok(false);
            }
        }
        let mut held_back = false;
        for webhook in &waiting.webhooks {
            match self.deals_with(webhook, &waiting.inbox, remembered).await {
                Ok(Dealt::Started) => *started += 1,
                Ok(Dealt::SetAside) => {}
                Err(Later) => {
                    held_back = true;
                    break;
                }
            }
            if *started >= STARTS_IN_ONE_ROUND {
                break;
            }
        }
        let place = self.state().await?.place;
        self.confirms(&place, &mut remembered.confirmed).await?;
        if held_back {
            return Err(Later);
        }
        Ok(true)
    }

    async fn confirms(&self, place: &Place, confirmed: &mut Option<Place>) -> Result<(), Later> {
        let Some(inbox) = place.inbox() else {
            return Ok(());
        };
        if place.after() == 0 || confirmed.as_ref() == Some(place) {
            return Ok(());
        }
        self.during(self.held.inbox.confirm(inbox, place.after()))
            .await?;
        *confirmed = Some(place.clone());
        Ok(())
    }

    async fn deals_with(
        &self,
        webhook: &WaitingWebhook,
        inbox: &str,
        remembered: &mut Remembered,
    ) -> Result<Dealt, Later> {
        let _guard = self.changes.lock().await;
        self.held.holding.may_go_on().map_err(|_| Later)?;
        let mut state = self.state().await?;
        if state.place.inbox() != Some(inbox) || state.place.after() + 1 != webhook.order {
            return Err(Later);
        }
        let earlier = state.chosen_for(webhook.order).cloned();
        let tried_before = earlier.is_some();
        let Some(hook) = state.hook(&webhook.hook).cloned() else {
            let reason = DeadLetterReason::UnknownHook;
            let reason = if tried_before {
                reason.when_tried_before()
            } else {
                reason
            };
            let chat = earlier.map(|chosen| chosen.conversation_id);
            return self.sets_aside(state, webhook, chat, reason).await;
        };
        let turn = match self.reads(webhook, &hook) {
            Ok(turn) => turn,
            Err(reason) => {
                let reason = if tried_before {
                    reason.when_tried_before()
                } else {
                    reason
                };
                let chat = earlier.map(|chosen| chosen.conversation_id);
                return self.sets_aside(state, webhook, chat, reason).await;
            }
        };
        let chosen = match earlier {
            Some(chosen) => chosen,
            None => {
                let now = self.now_seconds();
                let chat = self.chat_for(&hook, &turn).await;
                let can_take = self.admitter.can_take(hook.creator(), &chat).await;
                let refused = match can_take {
                    Ok(()) | Err(CannotTake::CannotTell) => None,
                    Err(CannotTake::UnauthorizedCreator) => {
                        Some(DeadLetterReason::UnauthorizedCreator)
                    }
                    Err(CannotTake::ConversationUnavailable) => {
                        Some(DeadLetterReason::ConversationUnavailable)
                    }
                };
                if let Some(reason) = refused {
                    return self.sets_aside(state, webhook, Some(chat), reason).await;
                }
                let has_room = state
                    .hook_mut(&webhook.hook)
                    .is_some_and(|hook| hook.try_consume_turn_budget(now));
                if !has_room {
                    let reason = DeadLetterReason::BudgetExceeded;
                    return self.sets_aside(state, webhook, None, reason).await;
                }
                let chosen = ChosenChat {
                    order: webhook.order,
                    conversation_id: chat,
                    since_seconds: now,
                };
                state.chosen = Some(chosen.clone());
                self.saves(&state).await?;
                chosen
            }
        };
        self.held.holding.may_go_on().map_err(|_| Later)?;
        let asked = TurnRequest {
            hook_id: hook.hook_id(),
            creator: hook.creator(),
            conversation_id: &chosen.conversation_id,
            event_id: &turn.event_id,
            text: &turn.formatted_text,
        };
        let tried_since = remembered.tried_since(webhook.order, self.now_seconds());
        let reason = match self.admitter.admit_turn(asked).await {
            Ok(execution_id) => {
                return self
                    .has_started(state, webhook, &hook, &chosen, execution_id)
                    .await
            }
            Err(NoTurn::Later) if !chosen.has_held_too_long(tried_since, self.now_seconds()) => {
                return Err(Later)
            }
            Err(NoTurn::Later | NoTurn::Unconfirmed) => DeadLetterReason::TurnUnconfirmed,
            Err(NoTurn::UnauthorizedCreator) => DeadLetterReason::UnauthorizedCreator,
            Err(NoTurn::Refused) => DeadLetterReason::TurnRefused,
            Err(NoTurn::EventIdReused) => DeadLetterReason::EventIdReused,
        };
        let reason = if tried_before {
            reason.when_tried_before()
        } else {
            reason
        };
        let chat = chosen.conversation_id;
        self.sets_aside(state, webhook, Some(chat), reason).await
    }

    fn reads(
        &self,
        webhook: &WaitingWebhook,
        hook: &HookRecord,
    ) -> Result<ExtractedWebhookTurn, DeadLetterReason> {
        let request = self
            .held
            .inbox
            .open(webhook)
            .map_err(super::ports::NotOpened::into_reason)?;
        self.signatures
            .verify_and_extract(SignedWebhook {
                provider: hook.provider(),
                secret: hook.signing_secret(),
                url: hook.url(),
                webhook: &webhook.webhook,
                received_at_seconds: webhook.received_at_ms / 1000,
                request: &request,
            })
            .map_err(super::ports::SignatureProblem::into_reason)
    }

    async fn chat_for(&self, hook: &HookRecord, turn: &ExtractedWebhookTurn) -> String {
        if let Some(resolver) = self
            .resolver
            .as_ref()
            .filter(|_| !turn.github_refs.is_empty())
        {
            let found = resolver
                .resolve_github_conversation(hook.creator(), &turn.github_refs)
                .await;
            if let Some(chat) = found {
                let can_take = self.admitter.can_take(hook.creator(), &chat).await;
                if can_take.is_ok() {
                    return chat;
                }
            }
        }
        hook.conversation_id().to_owned()
    }

    async fn has_started(
        &self,
        mut state: HooksState,
        webhook: &WaitingWebhook,
        hook: &HookRecord,
        chosen: &ChosenChat,
        execution_id: String,
    ) -> Result<Dealt, Later> {
        let creator = hook.creator();
        self.tells(
            &webhook.webhook,
            CloudCaller {
                organization_id: creator.organization_id.clone(),
                principal_id: creator.principal_id.clone(),
                credential_id: creator.credential_id.clone(),
            },
            CloudAuditEvent::HookDeliveryAdmitted {
                hook_id: webhook.hook.clone(),
                conversation_id: chosen.conversation_id.clone(),
                seq: webhook.order,
                execution_id,
            },
        )
        .await?;
        let now = self.now_seconds();
        if let Some(hook) = state.hook_mut(&webhook.hook) {
            hook.record_delivered(now);
        }
        state.is_done_with(webhook.order);
        self.saves(&state).await?;
        Ok(Dealt::Started)
    }

    async fn sets_aside(
        &self,
        mut state: HooksState,
        webhook: &WaitingWebhook,
        chat: Option<String>,
        reason: DeadLetterReason,
    ) -> Result<Dealt, Later> {
        let hook = state.hook(&webhook.hook);
        let caller = hook.map_or_else(inbox_itself, |hook| CloudCaller {
            organization_id: hook.creator().organization_id.clone(),
            principal_id: hook.creator().principal_id.clone(),
            credential_id: hook.creator().credential_id.clone(),
        });
        let named = HookId::new(webhook.hook.clone())
            .ok()
            .map(|hook_id| DeadLetterHook {
                hook_id,
                label: hook.map(|hook| hook.label().clone()),
                provider: hook.map(HookRecord::provider),
            });
        self.tells(
            &webhook.webhook,
            caller,
            CloudAuditEvent::HookDeliveryDeadLettered {
                hook_id: webhook.hook.clone(),
                conversation_id: chat.clone(),
                seq: webhook.order,
                reason,
            },
        )
        .await?;
        let entry = DeadLetterEntry::new(
            webhook.webhook.clone(),
            named,
            chat,
            1,
            (webhook.received_at_ms / 1000).min(MAX_EXPIRES_AT_SECONDS),
            reason,
        );
        match entry {
            Ok(entry) => state.sets_aside(webhook.order, entry),
            Err(_) => state.is_done_with(webhook.order),
        }
        self.saves(&state).await?;
        Ok(Dealt::SetAside)
    }

    async fn tells(
        &self,
        operation_id: &str,
        caller: CloudCaller,
        event: CloudAuditEvent,
    ) -> Result<(), Later> {
        let record = CloudAuditRecord {
            operation_id: operation_id.to_owned(),
            caller,
            event,
        };
        self.audit.record(&record).await.map_err(|_| Later)
    }

    async fn state(&self) -> Result<HooksState, Later> {
        let generation = self.held.holding.generation();
        let state = self.store.load(generation).await.map_err(|_| Later)?;
        Ok(state.of(&self.held.owner))
    }

    async fn change(&self, change: impl FnOnce(&mut HooksState)) -> Result<(), Later> {
        let _guard = self.changes.lock().await;
        let mut state = self.state().await?;
        change(&mut state);
        self.saves(&state).await
    }

    async fn saves(&self, state: &HooksState) -> Result<(), Later> {
        self.held.holding.still().map_err(|_| Later)?;
        self.store
            .save(self.held.holding.generation(), state)
            .await
            .map_err(|_| Later)
    }

    async fn during<T>(
        &self,
        asked: impl std::future::Future<Output = Result<T, super::ports::InboxProblem>> + Send,
    ) -> Result<T, Later> {
        match self.held.holding.while_it_lasts(asked).await {
            Ok(Ok(answer)) => Ok(answer),
            Ok(Err(_)) | Err(_) => Err(Later),
        }
    }

    fn now_seconds(&self) -> u64 {
        (self.clock.unix_milliseconds() / 1000)
            .clamp(MIN_EXPIRES_AT_SECONDS, MAX_EXPIRES_AT_SECONDS)
    }
}

pub(super) fn inbox_itself() -> CloudCaller {
    CloudCaller {
        organization_id: "local".to_owned(),
        principal_id: "nessa-cloud-inbox".to_owned(),
        credential_id: "nessa-cloud-inbox".to_owned(),
    }
}

pub(super) async fn ties_up_loose_ends(
    inbox: &dyn CloudInbox,
    state: &HooksState,
    compares: bool,
) -> Vec<LooseEnd> {
    let mut tied = Vec::new();
    for asked in &state.unfinished {
        match inbox.make_hook(asked).await {
            Ok(made) => tied.push(LooseEnd::Found {
                request: asked.request.clone(),
                hook_id: made.hook_id,
            }),
            Err(problem) if problem.changed_nothing() => {
                tied.push(LooseEnd::NeverMade(asked.request.clone()));
            }
            Err(_) => return tied,
        }
    }
    for hook_id in &state.leaving {
        match inbox.remove_hook(hook_id).await {
            Ok(()) | Err(super::ports::InboxProblem::Gone) => {
                tied.push(LooseEnd::Gone(hook_id.clone()));
            }
            Err(_) => return tied,
        }
    }
    if tied.is_empty() && compares {
        if let Ok(there) = inbox.addresses().await {
            tied.push(LooseEnd::Compared(there));
        }
    }
    tied
}

pub(super) enum LooseEnd {
    Found { request: String, hook_id: HookId },
    NeverMade(String),
    Gone(HookId),
    Compared(Vec<HookId>),
}
