use sha2::{Digest, Sha256};
use std::{sync::Arc, time::Duration};

use nessa_account_key::application::{Holding, SignedIn};
use nessa_auth::application::{pairing::VerifiedIntroduction, ports::PortFuture};
use nessa_auth::domain::pairing::{DeviceKey, IntroductionRefusal};
use nessa_cloud_client::{CallError, CallProblem};
use nessa_cloud_contract::{DeviceKind as ListedKind, DeviceList};
use nessa_cloud_sealing::{from_text_32, introduction_statement, signed_by, IntroductionStatement};
use nessa_device_pairing::application::{
    Introducing, IntroductionAudit, IntroductionAuditOutcome, IntroductionAuditRecord,
    IntroductionAuditUnavailable, IntroductionVerifier,
};
use nessa_protocol::nessa_cloud::{
    decode_hex_32,
    devices::{validate_name, validate_platform, DeviceKind, IntroductionMessage},
    encode_hex,
    fingerprint::short_fingerprint_of,
    tokens::verify_phone_token,
};
use nessa_protocol::pairing::wire::{AccountIntroduction, PhoneOnListIntroduction};
use nessa_timer::clock::{sleep, timeout};
use tokio::sync::Mutex;

use crate::nessa_cloud::application::{CloudAudit, CloudAuditEvent, CloudAuditRecord, CloudCaller};
use crate::nessa_cloud::directory::application::AccountDevices;
use crate::nessa_cloud::domain::IssuerPublicKey;

pub const INTRODUCTION_CLOCK_SKEW_MS: u64 = 300_000;
const LIST_IS_READ_WITHIN: Duration = Duration::from_secs(12);
const LIST_RESTS_FOR: Duration = Duration::from_secs(2);

pub struct CloudIntroductionVerifier {
    issuer: IssuerPublicKey,
    signed_in: Arc<SignedIn>,
    devices: Arc<dyn AccountDevices>,
    one_read: Arc<Mutex<()>>,
}

impl CloudIntroductionVerifier {
    pub fn new(
        issuer: IssuerPublicKey,
        signed_in: Arc<SignedIn>,
        devices: Arc<dyn AccountDevices>,
    ) -> Self {
        Self {
            issuer,
            signed_in,
            devices,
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
        read.map_err(|error: CallError| match error.problem() {
            CallProblem::SignInRequired => IntroductionRefusal::NotThisAccount,
            _ => IntroductionRefusal::Unavailable,
        })
    }

    async fn check_token(
        &self,
        wire: &AccountIntroduction,
        gateway_key: [u8; 32],
        device_key: DeviceKey,
        now_ms: u64,
    ) -> Result<VerifiedIntroduction, IntroductionRefusal> {
        let claims = verify_phone_token(&wire.phone_token, self.issuer.as_bytes())
            .map_err(|_| IntroductionRefusal::NotThisAccount)?;
        if claims.exp.saturating_mul(1000) <= now_ms {
            return Err(IntroductionRefusal::NotThisAccount);
        }
        if decode_hex_32(&claims.phone_key) != Some(wire.phone_key) {
            return Err(IntroductionRefusal::Invalid);
        }
        let message = IntroductionMessage {
            native_key: gateway_key,
            device_key: *device_key.bytes(),
            attempt: *wire.attempt.bytes(),
            issued_at_ms: wire.issued_at_ms,
            phone_token: &wire.phone_token,
            device_name: &wire.device_name,
            platform: &wire.platform,
        };
        if !message.verify(&wire.phone_key, &wire.signature) {
            return Err(IntroductionRefusal::Invalid);
        }
        says_a_phone_now(&wire.device_name, &wire.platform, wire.issued_at_ms, now_ms)?;
        self.holds_for(&claims.user_id).await?;
        Ok(VerifiedIntroduction::new(
            wire.phone_key,
            wire.device_name.clone(),
            wire.platform.clone(),
            wire.attempt,
            message.token_digest(),
        ))
    }

    async fn check_listed(
        &self,
        wire: &PhoneOnListIntroduction,
        gateway_key: [u8; 32],
        device_key: DeviceKey,
        now_ms: u64,
    ) -> Result<VerifiedIntroduction, IntroductionRefusal> {
        says_a_phone_now(&wire.device_name, &wire.platform, wire.issued_at_ms, now_ms)?;
        self.holds_for(&wire.account).await?;
        let list = timeout(LIST_IS_READ_WITHIN, self.list_now(&wire.account))
            .await
            .unwrap_or(Err(IntroductionRefusal::Unavailable))?;
        if list.account != wire.account {
            return Err(IntroductionRefusal::NotThisAccount);
        }
        let listed = list
            .devices
            .iter()
            .find(|row| row.device == wire.device && row.sign_in == wire.sign_in)
            .ok_or(IntroductionRefusal::NotThisAccount)?;
        if listed.kind != ListedKind::Phone {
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

fn says_a_phone_now(
    name: &str,
    platform: &str,
    issued_at_ms: u64,
    now_ms: u64,
) -> Result<(), IntroductionRefusal> {
    if now_ms.abs_diff(issued_at_ms) > INTRODUCTION_CLOCK_SKEW_MS {
        return Err(IntroductionRefusal::Invalid);
    }
    validate_name(name).map_err(|_| IntroductionRefusal::Invalid)?;
    validate_platform(DeviceKind::Phone, platform).map_err(|_| IntroductionRefusal::Invalid)
}

impl IntroductionVerifier for CloudIntroductionVerifier {
    fn verify<'a>(
        &'a self,
        introducing: Introducing<'a>,
        gateway_key: [u8; 32],
        device_key: DeviceKey,
        now_ms: u64,
    ) -> PortFuture<'a, VerifiedIntroduction, IntroductionRefusal> {
        Box::pin(async move {
            match introducing {
                Introducing::Account(wire) => {
                    self.check_token(wire, gateway_key, device_key, now_ms)
                        .await
                }
                Introducing::Device(wire) => {
                    self.check_listed(wire, gateway_key, device_key, now_ms)
                        .await
                }
            }
        })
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
            let (operation_id, event) = match &record.outcome {
                IntroductionAuditOutcome::Introduced { invitation, .. } => {
                    let invitation = encode_hex(invitation.bytes());
                    (
                        format!("introduce-{invitation}"),
                        CloudAuditEvent::PhoneIntroduced {
                            invitation,
                            short_fingerprint: short_fingerprint_of(record.device.bytes()),
                        },
                    )
                }
                IntroductionAuditOutcome::Refused(cause) => (
                    operation_id().ok_or(IntroductionAuditUnavailable)?,
                    CloudAuditEvent::PhoneIntroductionRefused {
                        cause: refusal_slug(*cause),
                    },
                ),
            };
            self.audit
                .record(&CloudAuditRecord {
                    operation_id,
                    caller: CloudCaller {
                        organization_id: "local".into(),
                        principal_id: format!("device:{device}"),
                        credential_id: "native-pairing".into(),
                    },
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
