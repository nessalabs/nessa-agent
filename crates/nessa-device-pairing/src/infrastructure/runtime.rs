#[path = "owner_phone.rs"]
mod owner_phone;
use super::owner_admission::{OwnerAdmission, OwnerAdmissionRefusal, OwnerLease};
use super::{RegistrationError, RegistrationWorker};
use crate::alerts::application::{AlertChange, Forgotten, PhoneAlerts};
use crate::application::{
    Approval, CleanupError, DeviceStatusError, FreshStage, IntroducePhone, IntroductionAudit,
    IntroductionAuditOutcome, IntroductionAuditRecord, IntroductionVerifier, LinkingCaller,
    OwnerError, PairingOwner, PairingReceivers, ReadDevicePairing, ReadOwnerPhoneRecovery,
    ReceiverError, SettleCleanup, WaitingIntroductions,
};
use nessa_auth_pairing::{
    adapters::pairing::{
        credential_request_fingerprint, CryptoRng, ManualCode, NativeIdentity, NativeTransport,
        PairingCryptoError, RngCore, ServerAttempt, ServerInvitation,
    },
    application::pairing::{
        AttemptReservation, AuthorizePairing, GatewayKeyStore, Introduced, IntroductionStore,
        OwnerDecision, OwnerPhoneStore, PairingStore, PairingStoreError, PairingWorkerFault,
        RuntimeEnd,
    },
    domain::pairing::{
        AttemptFailure, AttemptId, ConsentClass, ConsentIntentId, DeviceKey, IntroductionRefusal,
        InvitationId, OwnerPhoneRequest, OwnerPhoneRequestId, PairingPhase, PairingPolicy,
        PairingRecord, PublicIntent,
    },
};
use nessa_auth_ports::{
    application::{
        ports::{AccessReader, Clock, PolicyEvaluator, PortFuture},
        session::AuthenticatedSession,
    },
    domain::{CredentialId, Resource},
};
use nessa_protocol::pairing::socket::worker_fault;
use nessa_protocol::pairing::wire::PhoneOnListIntroduction;
use nessa_protocol::pairing::DevicePairingStatus;
use nessa_session_view::fence_capture::FenceCapture;
pub use owner_phone::PhoneAuthorization;
use std::{
    io::{Read, Write},
    net::SocketAddr,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, OnceLock,
    },
};
use tokio::{
    runtime::Handle,
    sync::{watch, Mutex, Semaphore},
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PairingRuntimeError {
    Owner(OwnerError),
    Registration(RegistrationError),
    Enrollment(PairingStoreError),
    Crypto(PairingCryptoError),
    Handshake {
        failure: PairingCryptoError,
        settlement: Option<PairingStoreError>,
    },
    WorkerFault(PairingWorkerFault),
    Busy,
    Entropy,
    NoInvitation,
    Receiver(ReceiverError),
    Cleanup(CleanupError),
    ShuttingDown,
}
pub struct PairingRuntimeDependencies {
    pub enrollments: Arc<dyn PairingStore>,
    pub originals: Arc<dyn OwnerPhoneStore>,
    pub access: Arc<dyn AccessReader>,
    pub policy: Arc<dyn PolicyEvaluator>,
    pub receivers: Arc<dyn PairingReceivers>,
    pub clock: Arc<dyn Clock>,
    pub gateway: Resource,
    pub key_store: Arc<dyn GatewayKeyStore>,
    pub identity: NativeIdentity,
    pub tunnel_secrets: std::sync::Arc<dyn crate::tunnel::application::DeviceTunnelSecrets>,
    pub phone_alerts: Arc<dyn PhoneAlerts>,
    pub introductions: Arc<dyn IntroductionStore>,
}
pub struct IntroductionWiring {
    pub verifier: Arc<dyn IntroductionVerifier>,
    pub audit: Arc<dyn IntroductionAudit>,
}
pub struct CreatedInvitation {
    record: PairingRecord,
    code: ManualCode,
}
impl CreatedInvitation {
    pub fn record(&self) -> &PairingRecord {
        &self.record
    }
    pub fn code(&self) -> &ManualCode {
        &self.code
    }
}
pub enum BeginPairing {
    Admitted(Box<ServerHandshake>),
    Existing(DevicePairingStatus),
}
pub struct ServerHandshake {
    public: PublicIntent,
    state: ServerAttempt,
    response: Vec<u8>,
}
impl ServerHandshake {
    pub fn response(&self) -> &[u8] {
        &self.response
    }
    pub fn public(&self) -> PublicIntent {
        self.public
    }
}
struct AvailableSetup {
    id: InvitationId,
    setup: Arc<ServerInvitation>,
}
pub struct GatewayPairing {
    dependencies: Arc<PairingRuntimeDependencies>,
    registration: RegistrationWorker,
    creating: Arc<Semaphore>,
    owners: OwnerAdmission,
    available: Arc<Mutex<Option<AvailableSetup>>>,
    native_endpoint: OnceLock<SocketAddr>,
    inventory: Arc<OnceLock<Arc<dyn FenceCapture>>>,
    introduction: OnceLock<IntroductionWiring>,
    introductions_changed: watch::Sender<u64>,
    sign_ins_ended: AtomicU64,
}
impl GatewayPairing {
    pub fn open(dependencies: PairingRuntimeDependencies) -> Result<Self, PairingRuntimeError> {
        let enrollments = dependencies.enrollments.as_ref();
        let clock = dependencies.clock.as_ref();
        for record in enrollments
            .pending_pairings()
            .map_err(PairingRuntimeError::Enrollment)?
        {
            if record.intent().resource() != &dependencies.gateway {
                continue;
            }
            let record = enrollments
                .expire_pairing_if_due(record.id(), clock)
                .map_err(PairingRuntimeError::Enrollment)?;
            if record.phase() == PairingPhase::Available {
                enrollments
                    .end_pairing(record.id(), RuntimeEnd::Restarted, clock)
                    .map_err(PairingRuntimeError::Enrollment)?;
            }
        }
        Ok(Self {
            dependencies: Arc::new(dependencies),
            registration: RegistrationWorker::new(),
            creating: Arc::new(Semaphore::new(1)),
            owners: OwnerAdmission::new(),
            available: Arc::new(Mutex::new(None)),
            native_endpoint: OnceLock::new(),
            inventory: Arc::new(OnceLock::new()),
            introduction: OnceLock::new(),
            introductions_changed: watch::Sender::new(0),
            sign_ins_ended: AtomicU64::new(0),
        })
    }
    pub fn native_endpoint(&self) -> Option<(SocketAddr, [u8; 44])> {
        let endpoint = *self.native_endpoint.get()?;
        OwnerPhoneRequest::validate_endpoint(endpoint).ok()?;
        Some((endpoint, self.dependencies.identity.public_spki()))
    }
    pub fn publish_native_endpoint(&self, endpoint: SocketAddr) -> Result<(), PairingRuntimeError> {
        match self.native_endpoint.set(endpoint) {
            Ok(()) => Ok(()),
            Err(_) if self.native_endpoint.get() == Some(&endpoint) => Ok(()),
            Err(_) => Err(PairingRuntimeError::Crypto(
                PairingCryptoError::InvalidContext,
            )),
        }
    }
    pub fn bind_fence_capture(&self, capture: Arc<dyn FenceCapture>) {
        let _ = self.inventory.set(capture);
    }
    pub fn bind_introductions(&self, wiring: IntroductionWiring) {
        let _ = self.introduction.set(wiring);
    }
    pub fn introductions_changed(&self) -> watch::Receiver<u64> {
        self.introductions_changed.subscribe()
    }
    pub fn tell_introductions_again(&self) {
        self.introductions_changed
            .send_modify(|generation| *generation += 1);
    }
    pub(super) async fn record_allowed(
        &self,
        session: &AuthenticatedSession,
        invitation: InvitationId,
        device: DeviceKey,
    ) -> Result<(), PairingRuntimeError> {
        let wiring = self.introduction.get().ok_or(PairingRuntimeError::Busy)?;
        let context = session.context();
        let record = IntroductionAuditRecord {
            device,
            outcome: IntroductionAuditOutcome::AllowedByChoice {
                invitation,
                owner: LinkingCaller {
                    organization_id: context.organization_id().as_str().to_owned(),
                    principal_id: context.principal_id().as_str().to_owned(),
                    credential_id: context.credential_id().as_str().to_owned(),
                },
            },
        };
        wiring.audit.record(&record).await.map_err(|_| {
            tracing::warn!("a device allowed by the owner's choice could not be recorded");
            PairingRuntimeError::Busy
        })
    }
    fn announce_if_introduced(&self, record: &PairingRecord) {
        if record.account_introduced() {
            self.introductions_changed
                .send_modify(|generation| *generation += 1);
        }
    }
    pub async fn introduce<S: Read + Write>(
        &self,
        channel: &NativeTransport<S>,
        introduction: &PhoneOnListIntroduction,
        entropy: &mut (impl RngCore + CryptoRng),
    ) -> Result<(PublicIntent, DevicePairingStatus), IntroductionRefusal> {
        self.verify_channel(channel)
            .map_err(|_| IntroductionRefusal::Invalid)?;
        let wiring = self
            .introduction
            .get()
            .ok_or(IntroductionRefusal::Unavailable)?;
        let sign_ins_ended = self.sign_ins_ended.load(Ordering::SeqCst);
        let mut bytes = [0; 32];
        entropy
            .try_fill_bytes(&mut bytes)
            .map_err(|_| IntroductionRefusal::Unavailable)?;
        let mut invitation = [0; 16];
        invitation.copy_from_slice(&bytes[..16]);
        let mut consent = [0; 16];
        consent.copy_from_slice(&bytes[16..]);
        let device = channel.device_proof().key();
        let dependencies = self.dependencies.as_ref();
        let introduced = IntroducePhone {
            verifier: wiring.verifier.as_ref(),
            audit: wiring.audit.as_ref(),
            introductions: dependencies.introductions.as_ref(),
            enrollments: dependencies.enrollments.as_ref(),
            gateway: &dependencies.gateway,
            clock: dependencies.clock.as_ref(),
        }
        .execute(
            introduction,
            dependencies.identity.public_key(),
            device,
            (InvitationId::new(invitation), ConsentIntentId::new(consent)),
        )
        .await?;
        let introduced = match introduced {
            Introduced::Created(record)
                if self.sign_ins_ended.load(Ordering::SeqCst) != sign_ins_ended =>
            {
                let ended = dependencies.enrollments.end_pairing(
                    record.id(),
                    RuntimeEnd::SignedOut,
                    dependencies.clock.as_ref(),
                );
                self.announce_if_introduced(&record);
                Introduced::Existing(ended.map_err(|error| {
                    tracing::error!(
                        ?error,
                        "a phone introduced as the sign-in ended still waits"
                    );
                    IntroductionRefusal::Unavailable
                })?)
            }
            introduced => introduced,
        };
        let record = introduced.record().clone();
        let attempt = record
            .claim_binding()
            .map(|(attempt, _)| attempt)
            .ok_or(IntroductionRefusal::Unavailable)?;
        let public = PublicIntent::from_record(&record, attempt)
            .map_err(|_| IntroductionRefusal::Unavailable)?;
        let status = match introduced {
            Introduced::Created(record) => {
                self.announce_if_introduced(&record);
                DevicePairingStatus::Claimed(Box::new(record))
            }
            Introduced::Existing(record) => {
                let status = ReadDevicePairing {
                    enrollments: dependencies.enrollments.as_ref(),
                    receivers: dependencies.receivers.as_ref(),
                    clock: dependencies.clock.as_ref(),
                }
                .execute(record.id(), attempt, channel.device_proof())
                .map_err(|_| IntroductionRefusal::Unavailable)?;
                self.seal_tunnel_secret(status)
                    .map_err(|_| IntroductionRefusal::Unavailable)?
            }
        };
        Ok((public, status))
    }
    async fn end_waiting(&self) -> Result<(), PairingStoreError> {
        self.sign_ins_ended.fetch_add(1, Ordering::SeqCst);
        let dependencies = self.dependencies.clone();
        let ended = nessa_telemetry::blocking(move || {
            let mut first = None;
            for record in dependencies.enrollments.pending_pairings()? {
                if !record.account_introduced()
                    || record.intent().resource() != &dependencies.gateway
                {
                    continue;
                }
                let ended = dependencies.enrollments.end_pairing(
                    record.id(),
                    RuntimeEnd::SignedOut,
                    dependencies.clock.as_ref(),
                );
                if let Err(error) = ended {
                    first.get_or_insert(error);
                }
            }
            first.map_or(Ok(()), Err)
        })
        .await
        .unwrap_or(Err(PairingStoreError::Unavailable));
        self.introductions_changed
            .send_modify(|generation| *generation += 1);
        ended
    }
    fn owner_from(dependencies: &PairingRuntimeDependencies) -> PairingOwner<'_> {
        PairingOwner {
            authorization: AuthorizePairing {
                access: dependencies.access.as_ref(),
                policy: dependencies.policy.as_ref(),
                clock: dependencies.clock.as_ref(),
            },
            enrollments: &dependencies.enrollments,
            receivers: dependencies.receivers.as_ref(),
            gateway: &dependencies.gateway,
            policy: PairingPolicy::initial(),
            clock: dependencies.clock.as_ref(),
        }
    }
    async fn owner_command<T: Send + 'static>(
        &self,
        command: impl FnOnce(&PairingOwner<'_>, &Handle) -> Result<T, OwnerError> + Send + 'static,
    ) -> Result<T, PairingRuntimeError> {
        let lease = self.admit_owner()?;
        let dependencies = self.dependencies.clone();
        let available = self.available.clone();
        let handle = Handle::current();
        nessa_telemetry::blocking(move || {
            let _lease = lease;
            run_owner(&dependencies, &available, &handle, command)
        })
        .await
        .map_err(|error| PairingRuntimeError::WorkerFault(worker_fault(error)))?
        .map_err(PairingRuntimeError::Owner)
    }
    pub fn identity(&self) -> &NativeIdentity {
        &self.dependencies.identity
    }
    pub async fn pending(
        &self,
        session: &AuthenticatedSession,
    ) -> Result<Box<[PairingRecord]>, PairingRuntimeError> {
        let session = session.clone();
        self.owner_command(move |owner, handle| handle.block_on(owner.pending(&session)))
            .await
    }
    pub async fn create<R: RngCore + CryptoRng + Send + 'static>(
        self: &Arc<Self>,
        session: AuthenticatedSession,
        class: ConsentClass,
        same_person: bool,
        entropy: R,
    ) -> Result<CreatedInvitation, PairingRuntimeError> {
        let owner_lease = self.admit_owner()?;
        let permit = self
            .creating
            .clone()
            .try_acquire_owned()
            .map_err(|_| PairingRuntimeError::Busy)?;
        let owner = self.clone();
        let handle = Handle::current();
        nessa_telemetry::blocking(move || {
            let _owner_lease = owner_lease;
            let _permit = permit;
            let runtime = owner;
            runtime.create_blocking(&handle, &session, class, same_person, entropy)
        })
        .await
        .map_err(|error| PairingRuntimeError::WorkerFault(worker_fault(error)))?
    }
    fn create_blocking<R: RngCore + CryptoRng>(
        &self,
        handle: &Handle,
        session: &AuthenticatedSession,
        class: ConsentClass,
        same_person: bool,
        mut entropy: R,
    ) -> Result<CreatedInvitation, PairingRuntimeError> {
        let mut bytes = [0; 32];
        entropy
            .try_fill_bytes(&mut bytes)
            .map_err(|_| PairingRuntimeError::Entropy)?;
        let mut invite = [0; 16];
        invite.copy_from_slice(&bytes[..16]);
        let mut consent = [0; 16];
        consent.copy_from_slice(&bytes[16..]);
        let prepared = run_owner(
            &self.dependencies,
            &self.available,
            handle,
            |owner, handle| {
                handle.block_on(owner.prepare(
                    session,
                    InvitationId::new(invite),
                    ConsentIntentId::new(consent),
                    class,
                    same_person,
                ))
            },
        )
        .map_err(PairingRuntimeError::Owner)?;
        let registered = self
            .registration
            .register(entropy, prepared.record().id(), &self.dependencies.identity)
            .map_err(PairingRuntimeError::Registration)?;
        run_owner(
            &self.dependencies,
            &self.available,
            handle,
            |owner, handle| {
                let mut slot = self.available.blocking_lock();
                let record = handle.block_on(owner.create(prepared))?;
                *slot = Some(AvailableSetup {
                    id: record.id(),
                    setup: Arc::new(registered.setup),
                });
                Ok(CreatedInvitation {
                    record,
                    code: registered.code,
                })
            },
        )
        .map_err(PairingRuntimeError::Owner)
    }
    pub async fn hello(&self, attempt: AttemptId) -> Result<PublicIntent, PairingRuntimeError> {
        let id = self
            .available
            .lock()
            .await
            .as_ref()
            .map(|setup| setup.id)
            .ok_or(PairingRuntimeError::NoInvitation)?;
        let record = self.expire(id).await?;
        if record.phase() != PairingPhase::Available {
            return Err(PairingRuntimeError::NoInvitation);
        }
        PublicIntent::from_record(&record, attempt)
            .map_err(|error| PairingRuntimeError::Enrollment(PairingStoreError::Domain(error)))
    }
    pub async fn begin<S: Read + Write>(
        &self,
        channel: &NativeTransport<S>,
        public: PublicIntent,
        request: &[u8],
        entropy: &mut (impl RngCore + CryptoRng),
    ) -> Result<BeginPairing, PairingRuntimeError> {
        self.verify_channel(channel)?;
        let record = self
            .dependencies
            .enrollments
            .read_pairing(public.invitation())
            .map_err(PairingRuntimeError::Enrollment)?;
        if PublicIntent::from_record(&record, public.attempt())
            .map_err(|error| PairingRuntimeError::Enrollment(PairingStoreError::Domain(error)))?
            != public
        {
            return Err(PairingRuntimeError::Crypto(
                PairingCryptoError::InvalidContext,
            ));
        }
        let input = credential_request_fingerprint(request).map_err(PairingRuntimeError::Crypto)?;
        let reservation = match self.dependencies.enrollments.reserve_attempt(
            public.invitation(),
            public.attempt(),
            channel.device_proof(),
            input,
            self.dependencies.clock.as_ref(),
        ) {
            Ok(reservation) => reservation,
            Err(error) => return Err(self.refused_by_store(public.invitation(), error).await),
        };
        if matches!(reservation, AttemptReservation::Existing(_)) {
            return self
                .status(channel, public)
                .await
                .map(BeginPairing::Existing);
        }
        let slot = self.available.lock().await;
        let setup = slot
            .as_ref()
            .filter(|slot| slot.id == public.invitation())
            .map(|slot| slot.setup.clone());
        drop(slot);
        let result = setup
            .ok_or(PairingCryptoError::Unavailable)
            .and_then(|setup| setup.start(entropy, request, channel.pairing_context(public)?));
        match result {
            Ok((state, response)) => Ok(BeginPairing::Admitted(Box::new(ServerHandshake {
                public,
                state,
                response,
            }))),
            Err(failure) => Err(self.settle_crypto_failure(channel, public, failure)),
        }
    }
    pub async fn finish<S: Read + Write>(
        &self,
        channel: &NativeTransport<S>,
        handshake: ServerHandshake,
        message: &[u8],
    ) -> Result<PairingRecord, PairingRuntimeError> {
        self.verify_channel(channel)?;
        let current = channel
            .pairing_context(handshake.public)
            .map_err(PairingRuntimeError::Crypto)?;
        if handshake.state.context().as_bytes() != current.as_bytes() {
            return Err(PairingRuntimeError::Crypto(
                PairingCryptoError::InvalidContext,
            ));
        }
        let confirmed = handshake
            .state
            .finish(message)
            .map_err(|failure| self.settle_crypto_failure(channel, handshake.public, failure))?;
        let record = match self
            .dependencies
            .enrollments
            .confirm_claim(confirmed.proof(), self.dependencies.clock.as_ref())
        {
            Ok(record) => record,
            Err(error) => {
                return Err(self
                    .refused_by_store(handshake.public.invitation(), error)
                    .await)
            }
        };
        self.discard_if_ended(&record).await;
        Ok(record)
    }
    pub async fn status<S: Read + Write>(
        &self,
        channel: &NativeTransport<S>,
        public: PublicIntent,
    ) -> Result<DevicePairingStatus, PairingRuntimeError> {
        self.verify_channel(channel)?;
        let record = self
            .dependencies
            .enrollments
            .read_pairing(public.invitation())
            .map_err(PairingRuntimeError::Enrollment)?;
        if PublicIntent::from_record(&record, public.attempt())
            .map_err(|error| PairingRuntimeError::Enrollment(PairingStoreError::Domain(error)))?
            != public
        {
            return Err(PairingRuntimeError::Crypto(
                PairingCryptoError::InvalidContext,
            ));
        }
        let status = ReadDevicePairing {
            enrollments: self.dependencies.enrollments.as_ref(),
            receivers: self.dependencies.receivers.as_ref(),
            clock: self.dependencies.clock.as_ref(),
        }
        .execute(
            public.invitation(),
            public.attempt(),
            channel.device_proof(),
        )
        .map_err(|error| match error {
            DeviceStatusError::Enrollment(error) => PairingRuntimeError::Enrollment(error),
            DeviceStatusError::Receiver(error) => PairingRuntimeError::Receiver(error),
        })?;
        discard_ended(&mut *self.available.lock().await, &self.dependencies);
        self.settle_if_ended(public.invitation()).await;
        self.seal_tunnel_secret(status)
    }

    fn seal_tunnel_secret(
        &self,
        status: DevicePairingStatus,
    ) -> Result<DevicePairingStatus, PairingRuntimeError> {
        let DevicePairingStatus::Active {
            record,
            access_epoch,
            ..
        } = status
        else {
            return Ok(status);
        };
        let credential = record.credential().ok_or(PairingRuntimeError::Enrollment(
            PairingStoreError::Unavailable,
        ))?;
        let device = record.claim_binding().map(|(_, key)| *key.bytes()).ok_or(
            PairingRuntimeError::Enrollment(PairingStoreError::Unavailable),
        )?;
        let initiator = record.intent().owner().as_str();
        let secret = self
            .dependencies
            .tunnel_secrets
            .issue(credential.as_str(), &device, initiator)
            .map_err(|_| PairingRuntimeError::Enrollment(PairingStoreError::Unavailable))?;
        Ok(DevicePairingStatus::Active {
            record,
            access_epoch,
            tunnel_secret: nessa_protocol::tunnel::TunnelSecret::new(secret),
        })
    }
    pub fn recover_owner_phone<S: Read + Write>(
        &self,
        channel: &NativeTransport<S>,
        request: OwnerPhoneRequestId,
        digest: &[u8; 32],
    ) -> Result<(PublicIntent, DevicePairingStatus), PairingRuntimeError> {
        self.verify_channel(channel)?;
        let (public, status) = ReadOwnerPhoneRecovery {
            originals: self.dependencies.originals.as_ref(),
            receivers: self.dependencies.receivers.as_ref(),
        }
        .execute(request, digest, channel.device_proof())
        .map_err(|error| match error {
            DeviceStatusError::Enrollment(error) => PairingRuntimeError::Enrollment(error),
            DeviceStatusError::Receiver(error) => PairingRuntimeError::Receiver(error),
        })?;
        self.seal_tunnel_secret(status)
            .map(|status| (public, status))
    }
    pub fn tunnel_secrets(
        &self,
    ) -> std::sync::Arc<dyn crate::tunnel::application::DeviceTunnelSecrets> {
        self.dependencies.tunnel_secrets.clone()
    }
    pub fn phone_alerts(&self) -> Arc<dyn PhoneAlerts> {
        self.dependencies.phone_alerts.clone()
    }
    pub async fn owner_status(
        &self,
        session: &AuthenticatedSession,
        id: InvitationId,
    ) -> Result<PairingRecord, PairingRuntimeError> {
        let session = session.clone();
        self.owner_command(move |owner, handle| handle.block_on(owner.status(&session, id)))
            .await
    }
    pub async fn approve<R: RngCore + CryptoRng + Send + 'static>(
        &self,
        session: &AuthenticatedSession,
        id: InvitationId,
        key: DeviceKey,
        entropy: R,
    ) -> Result<Approval, PairingRuntimeError> {
        self.approve_while(session, id, key, entropy, || true).await
    }
    pub(super) async fn approve_while<R: RngCore + CryptoRng + Send + 'static>(
        &self,
        session: &AuthenticatedSession,
        id: InvitationId,
        key: DeviceKey,
        mut entropy: R,
        holds: impl Fn() -> bool + Send + Sync + 'static,
    ) -> Result<Approval, PairingRuntimeError> {
        let mut bytes = [0; 32];
        entropy
            .try_fill_bytes(&mut bytes)
            .map_err(|_| PairingRuntimeError::Entropy)?;
        let credential = CredentialId::new(format!("device-{}", hex(&bytes[..16])))
            .map_err(|_| PairingRuntimeError::Entropy)?;
        let mut request = [0; 16];
        request.copy_from_slice(&bytes[16..]);
        let fresh = FreshStage {
            credential,
            request: AttemptId::new(request),
        };
        let session = session.clone();
        let approval = self
            .owner_command(move |owner, handle| {
                handle.block_on(owner.approve(&session, id, key, fresh, &holds))
            })
            .await?;
        self.announce_if_introduced(&approval.record);
        if let Approval {
            record,
            stopped: Some(stopped),
        } = &approval
        {
            tracing::warn!(
                invitation = ?id,
                ?stopped,
                retryable = stopped.retryable(),
                phase = ?record.phase(),
                "device pairing activation stopped"
            );
        }
        Ok(approval)
    }
    pub async fn decide(
        &self,
        session: &AuthenticatedSession,
        id: InvitationId,
        decision: OwnerDecision,
    ) -> Result<PairingRecord, PairingRuntimeError> {
        let session = session.clone();
        let initiator = session.context().principal_id().as_str().to_owned();
        let cancelled = matches!(decision, OwnerDecision::Cancel);
        let record = self.owner_command(move |owner, handle| {
            let record = handle.block_on(owner.decide(&session, id, decision))?;
            if !record.cleanup_pending() {
                return Ok(record);
            }
            let settled = handle.block_on(
                SettleCleanup {
                    enrollments: owner.enrollments,
                    receivers: owner.receivers,
                    clock: owner.clock,
                }
                .execute(id),
            );
            match settled {
                Ok(record) => Ok(record),
                Err(error) => {
                    tracing::warn!(invitation = ?id, ?error, "device pairing cleanup left pending");
                    owner
                        .enrollments
                        .read_pairing(id)
                        .map_err(OwnerError::Enrollment)
                }
            }
        })
        .await?;
        self.announce_if_introduced(&record);
        if cancelled {
            let credential = record.credential().cloned();
            let secrets = self.dependencies.tunnel_secrets.clone();
            let alerts = self.dependencies.phone_alerts.clone();
            let forgotten = nessa_telemetry::blocking(move || {
                credential.is_none_or(|credential| {
                    let secret = secrets.revoke(
                        credential.as_str(),
                        crate::tunnel::application::SecretRevocation::Unpaired,
                        &initiator,
                    );
                    let change = AlertChange {
                        credential: credential.as_str(),
                        request: "pairings.cancel",
                        by: &initiator,
                    };
                    let alerts = alerts.forget(change, Forgotten::Unpaired);
                    secret.is_ok() && alerts.is_ok()
                })
            });
            let forgotten = forgotten.await.unwrap_or(false);
            self.record_cancelled_credential().await;
            if !forgotten {
                return Err(PairingRuntimeError::Enrollment(
                    PairingStoreError::Unavailable,
                ));
            }
        }
        Ok(record)
    }
    async fn record_cancelled_credential(&self) {
        let Some(inventory) = self.inventory.get() else {
            return;
        };
        if let Err(error) = inventory.capture().await {
            tracing::warn!(
                ?error,
                "the deletion inventory was not updated after a pairing cancellation"
            );
        }
    }
    async fn settle_if_ended(&self, id: InvitationId) {
        let settled = SettleCleanup {
            enrollments: &self.dependencies.enrollments,
            receivers: self.dependencies.receivers.as_ref(),
            clock: self.dependencies.clock.as_ref(),
        }
        .execute(id)
        .await;
        if let Err(error) = settled {
            tracing::warn!(invitation = ?id, ?error, "device pairing cleanup left pending");
        }
    }
    pub async fn reconcile_cleanup(&self) -> Result<(), PairingRuntimeError> {
        let dependencies = self.dependencies.clone();
        let handle = Handle::current();
        nessa_telemetry::blocking(move || {
            let cleanup = SettleCleanup {
                enrollments: &dependencies.enrollments,
                receivers: dependencies.receivers.as_ref(),
                clock: dependencies.clock.as_ref(),
            };
            let mut first = None;
            for record in dependencies
                .enrollments
                .pending_pairings()
                .map_err(PairingRuntimeError::Enrollment)?
            {
                if record.intent().resource() != &dependencies.gateway || !record.cleanup_pending()
                {
                    continue;
                }
                if let Err(error) = handle.block_on(cleanup.execute(record.id())) {
                    first.get_or_insert(PairingRuntimeError::Cleanup(error));
                }
            }
            first.map_or(Ok(()), Err)
        })
        .await
        .map_err(|error| PairingRuntimeError::WorkerFault(worker_fault(error)))?
    }
    fn verify_channel<S: Read + Write>(
        &self,
        channel: &NativeTransport<S>,
    ) -> Result<(), PairingRuntimeError> {
        if channel.gateway_spki() != self.dependencies.identity.public_spki() {
            return Err(PairingRuntimeError::Crypto(
                PairingCryptoError::InvalidContext,
            ));
        }
        Ok(())
    }
    pub fn end_attempt<S: Read + Write>(
        &self,
        channel: &NativeTransport<S>,
        public: PublicIntent,
        cause: AttemptFailure,
    ) -> Result<(), PairingStoreError> {
        self.dependencies
            .enrollments
            .fail_attempt(
                public.invitation(),
                public.attempt(),
                channel.device_proof(),
                cause,
                self.dependencies.clock.as_ref(),
            )
            .map(|_| ())
    }
    fn settle_crypto_failure<S: Read + Write>(
        &self,
        channel: &NativeTransport<S>,
        public: PublicIntent,
        failure: PairingCryptoError,
    ) -> PairingRuntimeError {
        let cause = if failure == PairingCryptoError::InvalidProof {
            AttemptFailure::InvalidProof
        } else {
            AttemptFailure::VerifierUnavailable
        };
        let settlement = self
            .dependencies
            .enrollments
            .fail_attempt(
                public.invitation(),
                public.attempt(),
                channel.device_proof(),
                cause,
                self.dependencies.clock.as_ref(),
            )
            .err();
        PairingRuntimeError::Handshake {
            failure,
            settlement,
        }
    }
    async fn expire(&self, id: InvitationId) -> Result<PairingRecord, PairingRuntimeError> {
        let record = self
            .dependencies
            .enrollments
            .expire_pairing_if_due(id, self.dependencies.clock.as_ref())
            .map_err(PairingRuntimeError::Enrollment)?;
        self.discard_if_ended(&record).await;
        Ok(record)
    }
    async fn refused_by_store(
        &self,
        id: InvitationId,
        error: PairingStoreError,
    ) -> PairingRuntimeError {
        if matches!(error, PairingStoreError::Domain(_)) {
            self.expire(id).await.ok();
        }
        PairingRuntimeError::Enrollment(error)
    }
    async fn discard_if_ended(&self, record: &PairingRecord) {
        if record.phase() != PairingPhase::Available {
            let mut slot = self.available.lock().await;
            if slot.as_ref().is_some_and(|slot| slot.id == record.id()) {
                *slot = None;
            }
        }
    }
    fn admit_owner(&self) -> Result<OwnerLease, PairingRuntimeError> {
        self.owners.admit().map_err(|refusal| match refusal {
            OwnerAdmissionRefusal::Closed => PairingRuntimeError::ShuttingDown,
            OwnerAdmissionRefusal::Full => PairingRuntimeError::Busy,
        })
    }
    pub async fn shutdown(&self) {
        self.owners.close();
        self.registration.shutdown().await;
        self.owners.drained().await;
    }
}

impl WaitingIntroductions for GatewayPairing {
    fn end_with_sign_in(&self) -> PortFuture<'_, (), PairingStoreError> {
        Box::pin(self.end_waiting())
    }
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn discard_ended(slot: &mut Option<AvailableSetup>, dependencies: &PairingRuntimeDependencies) {
    let ended = slot.as_ref().is_some_and(|setup| {
        dependencies
            .enrollments
            .read_pairing(setup.id)
            .is_ok_and(|record| record.phase() != PairingPhase::Available)
    });
    if ended {
        *slot = None;
    }
}
fn run_owner<T>(
    dependencies: &PairingRuntimeDependencies,
    available: &Mutex<Option<AvailableSetup>>,
    handle: &Handle,
    command: impl FnOnce(&PairingOwner<'_>, &Handle) -> Result<T, OwnerError>,
) -> Result<T, OwnerError> {
    let result = command(&GatewayPairing::owner_from(dependencies), handle);
    discard_ended(&mut available.blocking_lock(), dependencies);
    result
}
