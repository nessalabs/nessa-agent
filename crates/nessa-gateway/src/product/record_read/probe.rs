//! Explicit native record carrier using the existing Product read owner.
use super::dispatch::use_case;
use crate::conversation::application::{
    PassiveRead, RecordReadError, RecordReadLease, RecordReadOperation, RecordReadValue,
};
use crate::product::state::ProductRouteState;
use nessa_auth::application::{
    ports::{AccessError, CredentialEvidence, CredentialVerifier},
    session::{AuthenticateSession, AuthenticatedSession, ReadCurrentSession},
};
use nessa_device_pairing::infrastructure::{
    NativeConnectionError, NativeConnectionFailure, PendingRecordCarrier,
};
use nessa_protocol::{
    conversation::{
        domain::ConversationId,
        read_scope::{validate_passive_read_selector, ReadRefusal},
    },
    pairing::{
        socket::LiveRecordDeadline,
        wire::{RecordCarrierMode, RecordCarrierOpen},
    },
    product::generated::{
        product_method::{CONVERSATION_RECORDS_HEAD, CONVERSATION_RECORDS_PAGE},
        MAX_PHYSICAL_RECORD_PAYLOAD_BYTES, MAX_RECORD_PAGE_PAYLOAD_BYTES, MAX_RECORD_PAGE_RECORDS,
    },
};
use nessa_sdk::infrastructure::session_storage::physical_record_schema;
use nessa_sync::replication::{
    application::{Access, RecordReadView, RecordSource, ScopeAuthorizer, SourceError},
    domain::{Page, PageRequest, Scope, SourceHead},
    infrastructure::session::{
        serve_live_record_session, serve_operation_capability_record_session, HintSignal,
        LiveRecordWait, RecordOperation, RecordOperationAuthorizer, SessionLimits,
    },
};
use std::{cell::Cell, io::ErrorKind, sync::Arc, time::Duration};
use tokio::{runtime::Handle, sync::OwnedSemaphorePermit};

const AUTH_BUDGET: Duration = Duration::from_secs(3);

pub(in crate::product) fn serve(
    runtime: &Handle,
    state: &ProductRouteState,
    verifier: &dyn CredentialVerifier,
    selection: PendingRecordCarrier<'_>,
    opening: RecordCarrierOpen,
    pair: bool,
) -> Result<(), NativeConnectionError> {
    let RecordCarrierOpen {
        credential,
        scope,
        access_epoch: epoch,
        mode,
    } = opening;
    let receiver = scope.receiver().as_str();
    let Ok(conversation) = ConversationId::new(scope.stream().as_str()) else {
        return selection.refuse();
    };
    if validate_passive_read_selector(receiver, epoch, &scope).is_err() {
        return selection.refuse();
    }
    let Ok(evidence) = CredentialEvidence::new(credential.as_str().as_bytes().to_vec()) else {
        return selection.refuse();
    };
    let Ok(Ok(session)) = runtime.block_on(async {
        nessa_timer::clock::timeout(
            AUTH_BUDGET,
            AuthenticateSession {
                policy: state.policy.as_ref(),
                verifier,
                access: state.access.as_ref(),
                clock: state.clock.as_ref(),
            }
            .execute(&evidence, &state.audience),
        )
        .await
    }) else {
        return selection.refuse();
    };
    let live = mode == RecordCarrierMode::LivePage;
    let Some(mounted) = state.reads.mounted_record_carrier.as_ref() else {
        return selection.refuse();
    };
    if !mounted.all_modes {
        let admitted = live
            && runtime
                .block_on(async {
                    nessa_timer::clock::timeout(AUTH_BUDGET, mounted.eligible_peer(&session)).await
                })
                .unwrap_or(false);
        if !admitted {
            return selection.refuse();
        }
    }
    let pair = mode == RecordCarrierMode::Page && pair;
    let remaining = Cell::new(if pair { 2 } else { 1 });
    let uncertain = Cell::new(false);
    let probe = Probe {
        runtime,
        state,
        session: &session,
        conversation: &conversation,
        receiver,
        epoch,
        scope: &scope,
        remaining: &remaining,
        mode,
        pair,
        uncertain: &uncertain,
        live_deadline: None,
    };
    let mut operations = probe;
    if operations.authorize_operation(&scope, RecordOperation::Head)
        != Access::Allowed(scope.clone())
        || (probe.mode != RecordCarrierMode::Head
            && operations.authorize_operation(&scope, RecordOperation::Page)
                != Access::Allowed(scope.clone()))
    {
        return selection.refuse();
    }
    let watch = if live {
        let Some(watch) = state
            .reads
            .record_watches
            .as_ref()
            .and_then(|watches| watches.watch(&conversation).ok())
        else {
            return selection.refuse();
        };
        Some(watch)
    } else {
        None
    };
    let (mut transport, live_deadline) = if live {
        let (transport, deadline) = selection.accept_live()?;
        (transport, Some(deadline))
    } else {
        (selection.accept()?, None)
    };
    let probe = Probe {
        live_deadline: live_deadline.as_ref(),
        ..probe
    };
    let mut operations = probe;
    // The bounded Bind already checks Head policy before the physical read
    // and before release. Its source matches the selector to the physical
    // identity; the selector is not itself an origin assertion.
    let mut scope_policy = probe;
    let limits = SessionLimits {
        control_bytes: 2048,
        bindings: 1,
    };
    let factory = |_: &Scope| {
        Ok(View {
            probe,
            permit: None,
        })
    };
    if let Some(mut watch) = watch {
        let signal = HintSignal::new();
        let wait = LiveRecordWait::new(
            signal.clone(),
            Duration::from_secs(1),
            Duration::from_secs(2),
        )
        .map_err(|_| NativeConnectionFailure::Io(ErrorKind::InvalidData))?;
        let mut wakes = tokio::task::JoinSet::new();
        wakes.spawn_on(
            async move {
                use nessa_sdk::application::agent_execution::sessions::ChangeWatchState;
                while watch.changed().await == ChangeWatchState::Dirty {
                    if signal.notify().is_err() {
                        break;
                    }
                }
            },
            runtime,
        );
        let result = serve_live_record_session(
            &mut transport,
            1,
            limits,
            &mut scope_policy,
            &mut operations,
            factory,
            &wait,
        );
        runtime.block_on(wakes.shutdown());
        return result.map_err(|_| NativeConnectionFailure::Io(ErrorKind::InvalidData).into());
    }
    serve_operation_capability_record_session(
        &mut transport,
        1,
        limits,
        &mut scope_policy,
        &mut operations,
        factory,
    )
    .map_err(|_| NativeConnectionFailure::Io(ErrorKind::InvalidData).into())
}

#[derive(Clone, Copy)]
struct Probe<'a> {
    runtime: &'a Handle,
    state: &'a ProductRouteState,
    session: &'a AuthenticatedSession,
    conversation: &'a ConversationId,
    receiver: &'a str,
    epoch: u64,
    scope: &'a Scope,
    remaining: &'a Cell<u8>,
    mode: RecordCarrierMode,
    pair: bool,
    uncertain: &'a Cell<bool>,
    live_deadline: Option<&'a LiveRecordDeadline>,
}

// The binary codec keeps this view through bounded encoding, then drops it
// before beginning a response write (the existing Product R64 handoff).
struct View<'a> {
    probe: Probe<'a>,
    permit: Option<Arc<OwnedSemaphorePermit>>,
}

impl Probe<'_> {
    fn reserve(&self) -> Result<(), SourceError> {
        let left = self
            .remaining
            .get()
            .checked_sub(1)
            .ok_or(SourceError::Denied)?;
        self.remaining.set(left);
        Ok(())
    }
}

impl View<'_> {
    fn read(&mut self, operation: RecordReadOperation) -> Result<RecordReadValue, SourceError> {
        let probe = self.probe;
        if probe.uncertain.get() {
            return Err(SourceError::Unavailable);
        }
        if self.permit.is_none() {
            self.permit = Some(Arc::new(
                probe
                    .state
                    .admission
                    .record_reads()
                    .clone()
                    .try_acquire_owned()
                    .map_err(|_| SourceError::Unavailable)?,
            ));
        }
        let permit = self
            .permit
            .as_ref()
            .expect("view permit was acquired")
            .clone();
        let use_case = use_case(probe.state).map_err(|_| SourceError::Unavailable)?;
        let result = probe.runtime.block_on(async {
            nessa_timer::clock::timeout(
                AUTH_BUDGET,
                use_case.execute(
                    probe.session,
                    probe.conversation,
                    probe.receiver,
                    probe.epoch,
                    operation,
                    RecordReadLease::new(permit),
                ),
            )
            .await
        });
        match result {
            Ok(Ok(result)) => Ok(result.value),
            Ok(Err(error)) => Err(read_error(error)),
            Err(_) => {
                // The worker can still own its lease. Do not admit a new read
                // on this connection even if global capacity remains.
                probe.uncertain.set(true);
                Err(SourceError::Unavailable)
            }
        }
    }
}

impl ScopeAuthorizer for Probe<'_> {
    fn authorize(&mut self, scope: &Scope) -> Access {
        if scope != self.scope {
            return Access::IdentityChanged;
        }
        match self.runtime.block_on(async {
            nessa_timer::clock::timeout(
                AUTH_BUDGET,
                ReadCurrentSession {
                    access: self.state.access.as_ref(),
                    clock: self.state.clock.as_ref(),
                }
                .execute(self.session),
            )
            .await
        }) {
            Ok(Ok(_)) => Access::Allowed(scope.clone()),
            Ok(Err(AccessError::CredentialRevoked | AccessError::CredentialExpired)) => {
                Access::Denied
            }
            _ => Access::Unverifiable,
        }
    }
}

impl RecordOperationAuthorizer for Probe<'_> {
    fn authorize_operation(&mut self, scope: &Scope, operation: RecordOperation) -> Access {
        if scope != self.scope {
            return Access::IdentityChanged;
        }
        if self.uncertain.get() {
            return Access::Unverifiable;
        }
        let (method, read) = match operation {
            // #121 asks Head independently for binding as well as HEAD_CAP.
            RecordOperation::Bind => return Access::Allowed(scope.clone()),
            RecordOperation::Head => (CONVERSATION_RECORDS_HEAD, PassiveRead::RecordHead),
            RecordOperation::Authorize | RecordOperation::Page
                if self.mode != RecordCarrierMode::Head =>
            {
                (CONVERSATION_RECORDS_PAGE, PassiveRead::RecordPage)
            }
            RecordOperation::Authorize | RecordOperation::Page => return Access::Denied,
        };
        let Ok(use_case) = use_case(self.state) else {
            return Access::Unverifiable;
        };
        match self.runtime.block_on(async {
            nessa_timer::clock::timeout(AUTH_BUDGET, async {
                crate::product::owner_phone::admit_method(self.state, self.session, method)
                    .await
                    .map_err(|_| ReadRefusal::Forbidden)?;
                use_case
                    .admission
                    .execute(
                        self.session,
                        self.conversation,
                        self.receiver,
                        self.epoch,
                        read,
                    )
                    .await
            })
            .await
        }) {
            Ok(Ok(_)) => {
                if matches!(operation, RecordOperation::Page)
                    && self
                        .live_deadline
                        .is_some_and(|deadline| deadline.renew().is_err())
                {
                    return Access::Unverifiable;
                }
                Access::Allowed(scope.clone())
            }
            Ok(Err(error)) => access_refused(error),
            Err(_) => Access::Unverifiable,
        }
    }
}

impl RecordSource for View<'_> {
    fn head(&mut self, scope: &Scope) -> Result<u64, SourceError> {
        if scope != self.probe.scope {
            return Err(SourceError::IdentityChanged);
        }
        match self.read(RecordReadOperation::Head)? {
            RecordReadValue::Head(head) if head.scope == *scope => Ok(head.head),
            _ => Err(SourceError::IdentityChanged),
        }
    }

    fn page(&mut self, request: &PageRequest) -> Result<Page, SourceError> {
        if self.probe.mode == RecordCarrierMode::Head {
            return Err(SourceError::Denied);
        }
        // The existing one-Page fixture spends its attempt even if the
        // host rejects its limits. The pair reserves validated Pages only.
        if !self.probe.pair && self.probe.mode == RecordCarrierMode::Page {
            self.probe.reserve()?;
        }
        if request.scope != *self.probe.scope {
            return Err(SourceError::IdentityChanged);
        }
        if request.max_records > MAX_RECORD_PAGE_RECORDS
            || request.max_payload_bytes > MAX_RECORD_PAGE_PAYLOAD_BYTES
            || request.max_record_bytes > MAX_PHYSICAL_RECORD_PAYLOAD_BYTES
        {
            return Err(SourceError::InvalidRequest);
        }
        if self.probe.pair {
            self.probe.reserve()?;
        }
        match self.read(RecordReadOperation::Page(request.clone()))? {
            RecordReadValue::Page(page) if page.request == *request => Ok(page),
            _ => Err(SourceError::IdentityChanged),
        }
    }
}

impl RecordReadView for View<'_> {
    fn view_head(&mut self, scope: &Scope) -> Result<SourceHead, SourceError> {
        if self.probe.mode == RecordCarrierMode::Head {
            self.probe.reserve()?;
        }
        // A Page view reads Head first. Reject an exhausted pair here, before
        // reaching either physical source. The reservation is still Page's.
        if self.probe.pair && self.probe.remaining.get() == 0 {
            return Err(SourceError::Denied);
        }
        if self.probe.scope.schema() != &physical_record_schema() {
            return Err(SourceError::IdentityChanged);
        }
        Ok(SourceHead::new(scope.clone(), self.head(scope)?, 0, 0))
    }
}

fn access_refused(error: ReadRefusal) -> Access {
    match error {
        ReadRefusal::StaleEpoch | ReadRefusal::WrongReceiver => Access::IdentityChanged,
        ReadRefusal::Unauthorized | ReadRefusal::Forbidden | ReadRefusal::WrongOwner => {
            Access::Denied
        }
        ReadRefusal::InvalidRequest | ReadRefusal::Unverifiable => Access::Unverifiable,
    }
}

fn read_error(error: RecordReadError) -> SourceError {
    match error {
        RecordReadError::Admission(reason) => match access_refused(reason) {
            Access::IdentityChanged => SourceError::IdentityChanged,
            Access::Denied => SourceError::Denied,
            _ => SourceError::Unavailable,
        },
        RecordReadError::Incompatible(error) => SourceError::Incompatible(error),
        RecordReadError::InvalidRequest => SourceError::InvalidRequest,
        RecordReadError::IdentityChanged => SourceError::IdentityChanged,
        RecordReadError::HistoryPruned => SourceError::Pruned,
        RecordReadError::RecordTooLarge => SourceError::OversizedRecord,
        RecordReadError::TemporarilyUnavailable
        | RecordReadError::WorkerPanicked
        | RecordReadError::ReadTimeout
        | RecordReadError::SourcePreparing => SourceError::Unavailable,
    }
}
