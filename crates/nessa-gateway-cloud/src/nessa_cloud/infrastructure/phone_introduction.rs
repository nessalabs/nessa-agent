use async_trait::async_trait;
use sha2::{Digest, Sha256};
use std::{
    sync::{Arc, Weak},
    time::Duration,
};

use nessa_account_sign_in::application::{Holding, SignedIn};
use nessa_auth_pairing::{
    application::pairing::VerifiedIntroduction,
    domain::pairing::{DeviceKey, IntroductionRefusal},
};
use nessa_auth_ports::application::ports::PortFuture;
use nessa_cloud_contract::{DeviceKind, DeviceList};
use nessa_cloud_sealing::{from_text_32, introduction_statement, signed_by, IntroductionStatement};
use nessa_device_pairing::application::{
    IntroductionAudit, IntroductionAuditOutcome, IntroductionAuditRecord,
    IntroductionAuditUnavailable, IntroductionVerifier, WaitingIntroductions,
};
use nessa_device_pairing::infrastructure::IntroductionWiring;
use nessa_protocol::nessa_cloud::{
    device_name::{validate_name, PHONE_PLATFORM},
    encode_hex,
    fingerprint::short_fingerprint_of,
};
use nessa_protocol::pairing::wire::PhoneOnListIntroduction;
use nessa_timer::clock::{sleep, timeout};
use tokio::sync::Mutex;

use crate::nessa_cloud::application::{
    CloudAudit, CloudAuditEvent, CloudAuditRecord, CloudCaller, CloudConnectionWatcher,
    NessaCloudConnections,
};
use crate::nessa_cloud::directory::application::AccountDevices;

pub const INTRODUCTION_CLOCK_SKEW_MS: u64 = 300_000;
const LIST_IS_READ_WITHIN: Duration = Duration::from_secs(12);
const LIST_RESTS_FOR: Duration = Duration::from_secs(2);

pub struct CloudIntroductionVerifier {
    signed_in: Arc<SignedIn>,
    devices: Arc<dyn AccountDevices>,
    waiting: Weak<dyn WaitingIntroductions>,
    one_read: Arc<Mutex<()>>,
}

impl CloudIntroductionVerifier {
    pub fn new(
        signed_in: Arc<SignedIn>,
        devices: Arc<dyn AccountDevices>,
        waiting: Weak<dyn WaitingIntroductions>,
    ) -> Self {
        Self {
            signed_in,
            devices,
            waiting,
            one_read: Arc::default(),
        }
    }

    async fn holds_for(&self, account: &str) -> Result<Arc<Holding>, IntroductionRefusal> {
        match self.signed_in.pass().await {
            Ok(Some(pass)) if pass.session().account == account => {
                pass.holds().map_err(|_| IntroductionRefusal::Unavailable)
            }
            Ok(None) if self.signed_in.is_ending() => Err(IntroductionRefusal::Unavailable),
            Ok(_) => Err(IntroductionRefusal::NotThisAccount),
            Err(_) => Err(IntroductionRefusal::Unavailable),
        }
    }

    async fn list_now(&self, account: &str) -> Result<DeviceList, IntroductionRefusal> {
        let one_read = self.one_read.clone().lock_owned().await;
        let holding = self.holds_for(account).await?;
        let read = self.devices.list(&holding).await;
        tokio::spawn(async move {
            sleep(LIST_RESTS_FOR).await;
            drop(one_read);
        });
        read.map_err(|_| IntroductionRefusal::Unavailable)
    }

    async fn check_listed(
        &self,
        wire: &PhoneOnListIntroduction,
        gateway_key: [u8; 32],
        device_key: DeviceKey,
    ) -> Result<VerifiedIntroduction, IntroductionRefusal> {
        says_a_phone(&wire.device_name, &wire.platform)?;
        self.holds_for(&wire.account).await?;
        let list = timeout(LIST_IS_READ_WITHIN, self.list_now(&wire.account))
            .await
            .unwrap_or(Err(IntroductionRefusal::Unavailable))?;
        let now_ms = self.devices.service_now_ms();
        if now_ms.abs_diff(wire.issued_at_ms) > INTRODUCTION_CLOCK_SKEW_MS {
            return Err(IntroductionRefusal::Invalid);
        }
        if list.account != wire.account {
            return Err(IntroductionRefusal::NotThisAccount);
        }
        let listed = list
            .devices
            .iter()
            .find(|row| row.device == wire.device && row.sign_in == wire.sign_in)
            .ok_or(IntroductionRefusal::NotThisAccount)?;
        if listed.kind != DeviceKind::Phone {
            return Err(IntroductionRefusal::Invalid);
        }
        let signing =
            from_text_32(&listed.signing).map_err(|_| IntroductionRefusal::Unavailable)?;
        let statement = introduction_statement(IntroductionStatement {
            account: &wire.account,
            device: &wire.device,
            sign_in: &wire.sign_in,
            native_key: &gateway_key,
            pairing_key: device_key.bytes(),
            attempt: wire.attempt.bytes(),
            issued_at_ms: wire.issued_at_ms,
            name: &wire.device_name,
            platform: &wire.platform,
        });
        if !signed_by(&signing, &statement, &wire.signature) {
            return Err(IntroductionRefusal::Invalid);
        }
        Ok(VerifiedIntroduction::new(
            signing,
            wire.device_name.clone(),
            wire.platform.clone(),
            wire.attempt,
            Sha256::digest(&statement).into(),
        ))
    }
}

fn says_a_phone(name: &str, platform: &str) -> Result<(), IntroductionRefusal> {
    if platform != PHONE_PLATFORM {
        return Err(IntroductionRefusal::Invalid);
    }
    validate_name(name).map_err(|_| IntroductionRefusal::Invalid)
}

impl IntroductionVerifier for CloudIntroductionVerifier {
    fn verify<'a>(
        &'a self,
        introduction: &'a PhoneOnListIntroduction,
        gateway_key: [u8; 32],
        device_key: DeviceKey,
    ) -> PortFuture<'a, VerifiedIntroduction, IntroductionRefusal> {
        Box::pin(self.check_listed(introduction, gateway_key, device_key))
    }
}

#[async_trait]
impl CloudConnectionWatcher for CloudIntroductionVerifier {
    async fn connection_ends(&self) {
        self.signed_in.ends().await;
        let Some(waiting) = self.waiting.upgrade() else {
            return;
        };
        if let Err(error) = waiting.end_with_sign_in().await {
            tracing::error!(
                ?error,
                "a phone that asked under the ended sign-in still waits"
            );
        }
    }

    fn connection_changed(&self) {}
}

pub fn phone_introductions(
    waiting: Arc<dyn WaitingIntroductions>,
    connections: &NessaCloudConnections,
    signed_in: Arc<SignedIn>,
    devices: Arc<dyn AccountDevices>,
    audit: Arc<dyn CloudAudit>,
) -> IntroductionWiring {
    let verifier = Arc::new(CloudIntroductionVerifier::new(
        signed_in,
        devices,
        Arc::downgrade(&waiting),
    ));
    let watcher: Arc<dyn CloudConnectionWatcher> = verifier.clone();
    connections.add_watcher(Arc::downgrade(&watcher));
    IntroductionWiring {
        verifier,
        audit: Arc::new(CloudIntroductionAudit::new(audit)),
    }
}

pub struct CloudIntroductionAudit {
    audit: Arc<dyn CloudAudit>,
}

impl CloudIntroductionAudit {
    pub fn new(audit: Arc<dyn CloudAudit>) -> Self {
        Self { audit }
    }
}

impl IntroductionAudit for CloudIntroductionAudit {
    fn record<'a>(
        &'a self,
        record: &'a IntroductionAuditRecord,
    ) -> PortFuture<'a, (), IntroductionAuditUnavailable> {
        Box::pin(async move {
            let device = encode_hex(record.device.bytes());
            let introducing = CloudCaller {
                organization_id: "local".into(),
                principal_id: format!("device:{device}"),
                credential_id: "native-pairing".into(),
            };
            let (operation_id, caller, event) = match &record.outcome {
                IntroductionAuditOutcome::Introduced { invitation, .. } => {
                    let invitation = encode_hex(invitation.bytes());
                    (
                        format!("introduce-{invitation}"),
                        introducing,
                        CloudAuditEvent::PhoneIntroduced {
                            invitation,
                            short_fingerprint: short_fingerprint_of(record.device.bytes()),
                        },
                    )
                }
                IntroductionAuditOutcome::AllowedByChoice { invitation, owner } => (
                    format!("introduce-allowed-{}", encode_hex(invitation.bytes())),
                    CloudCaller {
                        organization_id: owner.organization_id.clone(),
                        principal_id: owner.principal_id.clone(),
                        credential_id: owner.credential_id.clone(),
                    },
                    CloudAuditEvent::PhoneAllowedByChoice {
                        invitation: encode_hex(invitation.bytes()),
                        short_fingerprint: short_fingerprint_of(record.device.bytes()),
                    },
                ),
                IntroductionAuditOutcome::Refused(cause) => (
                    operation_id().ok_or(IntroductionAuditUnavailable)?,
                    introducing,
                    CloudAuditEvent::PhoneIntroductionRefused {
                        cause: refusal_slug(*cause),
                    },
                ),
            };
            self.audit
                .record(&CloudAuditRecord {
                    operation_id,
                    caller,
                    event,
                })
                .await
                .map_err(|_| IntroductionAuditUnavailable)
        })
    }
}

pub fn refusal_slug(cause: IntroductionRefusal) -> &'static str {
    match cause {
        IntroductionRefusal::NotThisAccount => "not_this_account",
        IntroductionRefusal::Unavailable => "unavailable",
        IntroductionRefusal::Busy => "busy",
        IntroductionRefusal::RecentlyDeclined => "recently_declined",
        IntroductionRefusal::Invalid => "invalid",
    }
}

fn operation_id() -> Option<String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).ok()?;
    Some(format!("introduce-refused-{}", encode_hex(&bytes)))
}
