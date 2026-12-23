//! One connection's subscriptions: what each follows, its task, and its
//! place on the way to the writer. The connection owns them; they go with it
//! (row S21).

use super::{
    delivery::SubscriptionDeliveries,
    target::{run, Cursor, Run, Target},
};
use crate::conversation::application::WindowFocus;
use crate::product::{
    conversation::conversation_id,
    event_sequence::EventSequence,
    refusals::nothing_done,
    socket::{success, valid_product_request},
    state::{note_limit, ProductRouteState},
};
use nessa_auth::application::session::AuthenticatedSession;
use nessa_contract_sessions::shapes::ConversationSubscribeResult;
use nessa_contract_sessions::{
    limits::{
        MAX_EVENT_SUBSCRIPTION_KINDS, MIN_EVENT_SUBSCRIPTION_KINDS,
        NON_NULL_EVENT_SUBSCRIPTION_OPTIONS, UNIQUE_EVENT_SUBSCRIPTION_KINDS,
    },
    shapes::{
        ConversationSubscribeEventsParams, ConversationSubscribeListParams,
        ConversationSubscribeParams, ConversationUnsubscribeParams,
    },
};
use nessa_product_values::shapes::ConversationErrorCode;
use nessa_product_values::{
    limits::{MAX_CONNECTION_CONVERSATION_SUBSCRIPTIONS, MAX_CONNECTION_LIST_SUBSCRIPTIONS},
    shapes::ConversationSubscriptionErrorCode,
};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use nessa_timer::clock::Instant;
use std::sync::Arc;
use tokio::{sync::OwnedSemaphorePermit, task::AbortHandle};

struct Entry {
    id: String,
    target: Target,
    task: AbortHandle,
}

pub(in crate::product) struct ConnectionSubscriptions {
    entries: Vec<Entry>,
    minted: u64,
    focus: Option<WindowFocus>,
    pub deliveries: Arc<SubscriptionDeliveries>,
}

impl ConnectionSubscriptions {
    /// Events continue `sequence`, the socket's one numbering.
    pub fn new(sequence: Arc<EventSequence>, focus: Option<WindowFocus>) -> Self {
        Self {
            entries: Vec::with_capacity(
                MAX_CONNECTION_CONVERSATION_SUBSCRIPTIONS + MAX_CONNECTION_LIST_SUBSCRIPTIONS,
            ),
            minted: 0,
            focus,
            deliveries: Arc::new(SubscriptionDeliveries::new(sequence)),
        }
    }

    /// The methods this owns, by their generated names.
    pub fn method(method: &str) -> bool {
        matches!(
            method,
            nessa_contract_sessions::methods::names::CONVERSATION_SUBSCRIBE
                | nessa_contract_sessions::methods::names::CONVERSATION_SUBSCRIBE_EVENTS
                | nessa_contract_sessions::methods::names::CONVERSATION_SUBSCRIBE_LIST
                | nessa_contract_sessions::methods::names::CONVERSATION_UNSUBSCRIBE
        )
    }

    /// A subscription is live while its task runs or its last frame waits
    /// for the writer; one that has gone frees its place.
    fn collect(&mut self) {
        let deliveries = &self.deliveries;
        self.entries
            .retain(|entry| !entry.task.is_finished() || deliveries.has(&entry.id));
    }

    pub fn stops(method: &str) -> bool {
        method == nessa_contract_sessions::methods::names::CONVERSATION_UNSUBSCRIBE
    }

    pub fn begin(
        &mut self,
        state: &ProductRouteState,
        session: &AuthenticatedSession,
        frame: RequestFrame,
        slot: Arc<OwnedSemaphorePermit>,
        received_at: Instant,
    ) -> Option<OutgoingMessage> {
        let invalid = || nothing_done(&frame.id, ConversationErrorCode::InvalidRequest.as_str());
        if !valid_product_request(&frame) {
            return Some(invalid());
        }
        self.collect();
        if Self::stops(&frame.method) {
            let Ok(params) =
                serde_json::from_value::<ConversationUnsubscribeParams>(frame.params.clone())
            else {
                return Some(invalid());
            };
            let Some(position) = self
                .entries
                .iter()
                .position(|entry| entry.id == params.subscription_id)
            else {
                return Some(nothing_done(
                    &frame.id,
                    ConversationSubscriptionErrorCode::UnknownSubscription.as_str(),
                ));
            };
            let entry = self.entries.remove(position);
            // Retired before the reply is queued: an offer the writer has not
            // taken is never written, so no frame follows the reply (row S16).
            self.deliveries.retire(&entry.id);
            entry.task.abort();
            return Some(success(
                &frame.id,
                &ConversationSubscribeResult {
                    subscription_id: entry.id,
                },
            ));
        }
        let target = if frame.method
            == nessa_contract_sessions::methods::names::CONVERSATION_SUBSCRIBE_EVENTS
        {
            if NON_NULL_EVENT_SUBSCRIPTION_OPTIONS.iter().any(|field| {
                frame
                    .params
                    .get(*field)
                    .is_some_and(serde_json::Value::is_null)
            }) {
                return Some(invalid());
            }
            let Ok(params) =
                serde_json::from_value::<ConversationSubscribeEventsParams>(frame.params.clone())
            else {
                return Some(invalid());
            };
            let Ok(conversation) = conversation_id(&params.conversation_id) else {
                return Some(invalid());
            };
            if params.after.is_some() && params.replay.is_some() {
                return Some(invalid());
            }
            if let Some(kinds) = &params.kinds {
                if !(MIN_EVENT_SUBSCRIPTION_KINDS..=MAX_EVENT_SUBSCRIPTION_KINDS)
                    .contains(&kinds.len())
                    || (UNIQUE_EVENT_SUBSCRIPTION_KINDS
                        && kinds
                            .iter()
                            .enumerate()
                            .any(|(index, kind)| kinds[..index].contains(kind)))
                {
                    return Some(invalid());
                }
            }
            Target::Events {
                conversation,
                after: params.after,
                replay: params.replay.unwrap_or(false),
                kinds: params
                    .kinds
                    .unwrap_or_default()
                    .into_iter()
                    .map(|kind| kind.as_str().to_owned())
                    .collect(),
            }
        } else if frame.method == nessa_contract_sessions::methods::names::CONVERSATION_SUBSCRIBE {
            let Ok(params) =
                serde_json::from_value::<ConversationSubscribeParams>(frame.params.clone())
            else {
                return Some(invalid());
            };
            let Ok(conversation) = conversation_id(&params.conversation_id) else {
                return Some(invalid());
            };
            let after = match params.after.as_ref().map(Cursor::decode) {
                Some(None) => return Some(invalid()),
                Some(Some(after)) => Some(after),
                None => None,
            };
            Target::View {
                conversation,
                after,
            }
        } else {
            let Ok(params) =
                serde_json::from_value::<ConversationSubscribeListParams>(frame.params.clone())
            else {
                return Some(invalid());
            };
            Target::List {
                archived: params.archived.unwrap_or(false),
            }
        };
        let not_configured = || {
            Some(nothing_done(
                &frame.id,
                ConversationErrorCode::ConversationsNotConfigured.as_str(),
            ))
        };
        let service = state.conversation.service.clone();
        if service.is_none() {
            return not_configured();
        }
        if self.entries.iter().any(|entry| entry.target.same(&target)) {
            return Some(nothing_done(
                &frame.id,
                ConversationSubscriptionErrorCode::SubscriptionDuplicate.as_str(),
            ));
        }
        let capacity = || {
            nothing_done(
                &frame.id,
                ConversationSubscriptionErrorCode::SubscriptionCapacity.as_str(),
            )
        };
        let (limit, of_kind, named) = match target {
            Target::View { .. } | Target::Events { .. } => (
                MAX_CONNECTION_CONVERSATION_SUBSCRIPTIONS,
                self.entries
                    .iter()
                    .filter(|entry| {
                        matches!(entry.target, Target::View { .. } | Target::Events { .. })
                    })
                    .count(),
                "socket.conversation_subscriptions",
            ),
            Target::List { .. } => (
                MAX_CONNECTION_LIST_SUBSCRIPTIONS,
                self.entries
                    .iter()
                    .filter(|entry| matches!(entry.target, Target::List { .. }))
                    .count(),
                "socket.list_subscriptions",
            ),
        };
        if of_kind >= limit {
            note_limit(named);
            return Some(capacity());
        }
        let Some(minted) = self.minted.checked_add(1) else {
            return Some(capacity());
        };
        let id = minted.to_string();
        if !self.deliveries.reserve(&id) {
            return Some(capacity());
        }
        self.minted = minted;
        let task = tokio::spawn(run(Run::new(
            state.clone(),
            service,
            session.clone(),
            id.clone(),
            frame.id,
            target.clone(),
            self.deliveries.clone(),
            slot,
            received_at,
            self.focus.clone(),
        )));
        self.entries.push(Entry {
            id,
            target,
            task: task.abort_handle(),
        });
        None
    }
}

impl Drop for ConnectionSubscriptions {
    fn drop(&mut self) {
        // Each task's sources and reads go with it (row S21).
        for entry in &self.entries {
            entry.task.abort();
        }
        self.deliveries.close();
    }
}
