//! Deliberately unmounted, Rust-only single-target retained catch-up.
use super::{
    current_owner_phone, ConversationId, Driver, NativeClientError, NativeSession,
    OwnerPhoneRecoveryFailure, PhoneStamp, ReadStop, SessionFailure, SessionStatus,
};
use nessa_client_core::retained::{
    JoinedRecordCompletion, JoinedRecordProgress, JoinedRecordRequest, RecordPilotEndpoint,
};
use std::{net::SocketAddr, sync::Arc};

/// Explicit route and target selected by trusted local host composition.
/// Do not construct it from incoming peer metadata or Product tunnel fallback.
#[doc(hidden)]
pub struct JoinedRetainedRoute {
    /// The selected numeric relay, with no direct or alternate-route fallback.
    pub relay: SocketAddr,
    /// The host-approved gateway pin, independently checked against issued state.
    pub pin: [u8; 44],
    /// The exact host-selected conversation whose existing checkpoint may be used.
    pub held_conversation: ConversationId,
}

impl NativeSession {
    /// Catch up at most one already-held record Page on an explicitly selected relay.
    /// This is not the full refresh result and is not exposed through UniFFI.
    /// `None` means no exact scope was available in the existing open cache.
    /// No route was tried and this operation did not open a cache.
    #[doc(hidden)]
    pub fn catch_up_joined_record(
        &self,
        route: &JoinedRetainedRoute,
        stamp: &PhoneStamp,
        requested: ConversationId,
        stop: Arc<ReadStop>,
    ) -> Result<Option<JoinedRecordCompletion<JoinedRecordProgress>>, SessionFailure> {
        self.catch_up_record_at(
            RecordPilotEndpoint::Relay(route.relay),
            route.pin,
            &route.held_conversation,
            stamp,
            requested,
            stop,
        )
    }

    /// Use only the explicit LAN endpoint; failure cannot start a relay.
    #[doc(hidden)]
    pub fn catch_up_direct_record(
        &self,
        address: SocketAddr,
        pin: [u8; 44],
        conversation: ConversationId,
        stamp: &PhoneStamp,
        stop: Arc<ReadStop>,
    ) -> Result<Option<JoinedRecordCompletion<JoinedRecordProgress>>, SessionFailure> {
        self.catch_up_record_at(
            RecordPilotEndpoint::Direct(address),
            pin,
            &conversation,
            stamp,
            conversation.clone(),
            stop,
        )
    }

    fn catch_up_record_at(
        &self,
        endpoint: RecordPilotEndpoint,
        pin: [u8; 44],
        held_conversation: &ConversationId,
        stamp: &PhoneStamp,
        requested: ConversationId,
        stop: Arc<ReadStop>,
    ) -> Result<Option<JoinedRecordCompletion<JoinedRecordProgress>>, SessionFailure> {
        let mut operation = self.enter(Some(stop.clone()))?;
        if stop.is_stopped() {
            return Err(SessionFailure::Stopped);
        }
        operation.driver().catch_up_joined_record(
            endpoint,
            pin,
            held_conversation,
            stamp,
            requested,
            stop,
        )
    }
}

impl Driver {
    fn catch_up_joined_record(
        &mut self,
        endpoint: RecordPilotEndpoint,
        pin: [u8; 44],
        held_conversation: &ConversationId,
        stamp: &PhoneStamp,
        requested: ConversationId,
        stop: Arc<ReadStop>,
    ) -> Result<Option<JoinedRecordCompletion<JoinedRecordProgress>>, SessionFailure> {
        if &requested != held_conversation {
            return Err(SessionFailure::Enrollment(NativeClientError::Refused));
        }
        let expires_ms = self.clock.elapsed_ms().saturating_add(5_000);
        self.accept_publication(stamp)?;
        if current_owner_phone(self.state.as_ref())
            .map_err(|error| {
                SessionFailure::Owner(Arc::new(SessionStatus::Owner(Err(
                    OwnerPhoneRecoveryFailure::Preparation(error),
                ))))
            })?
            .is_some()
        {
            return Err(SessionFailure::Enrollment(NativeClientError::Refused));
        }
        self.synchronize_received()
            .map_err(SessionFailure::Enrollment)?;
        // The pilot never opens, migrates or repairs a cache before the Bind.
        // A caller without the existing open retained owner has no pilot target.
        let Some(cache) = self.cache.as_mut() else {
            return Ok(None);
        };
        let Some(held_scope) = cache
            .held_joined_record_scope(stamp.receiver(), held_conversation)
            .map_err(SessionFailure::Cache)?
        else {
            return Ok(None);
        };
        // No connection/transaction survives the physical ownership handoff.
        // The operation guard still serializes this Driver; close can signal
        // through Gate and cannot report the Driver released while this runs.
        drop(self.cache.take());
        let result = self
            .runtime
            .block_on(self.enrollment.catch_up_joined_record(
                JoinedRecordRequest {
                    endpoint,
                    pin,
                    held_scope,
                    requested,
                    stop,
                    expires_ms,
                },
                self.received.clone(),
            ))
            .map_err(SessionFailure::Enrollment)?;
        // dispatch_owned joins the physical worker before returning. Only
        // then may another admitted operation lazily reopen this same cache.
        let status = SessionStatus::ReadOnly(Ok(result.initial().clone()));
        if let Some(value) = status.observation() {
            self.remember(value);
        }
        self.note_binding(&status);
        Ok(Some(result))
    }
}
