use std::sync::Arc;

use nessa_auth::application::{pairing::VerifiedIntroduction, ports::PortFuture};
use nessa_auth::domain::pairing::{DeviceKey, IntroductionRefusal};
use nessa_device_pairing::application::{
    IntroductionAudit, IntroductionAuditOutcome, IntroductionAuditRecord,
    IntroductionAuditUnavailable, IntroductionVerifier,
};
use nessa_protocol::nessa_cloud::{
    decode_hex_32,
    devices::{validate_name, validate_platform, DeviceKind, IntroductionMessage},
    encode_hex,
    fingerprint::short_fingerprint_of,
    tokens::verify_phone_token,
};
use nessa_protocol::pairing::wire::AccountIntroduction;

use crate::nessa_cloud::application::{
    CloudAudit, CloudAuditEvent, CloudAuditRecord, CloudCaller, NessaCloudConnections,
};
use crate::nessa_cloud::domain::IssuerPublicKey;

pub const INTRODUCTION_CLOCK_SKEW_MS: u64 = 300_000;

pub struct CloudIntroductionVerifier {
    issuer: IssuerPublicKey,
    connections: Arc<NessaCloudConnections>,
}

impl CloudIntroductionVerifier {
    pub fn new(issuer: IssuerPublicKey, connections: Arc<NessaCloudConnections>) -> Self {
        Self {
            issuer,
            connections,
        }
    }

    async fn check(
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
        if now_ms.abs_diff(wire.issued_at_ms) > INTRODUCTION_CLOCK_SKEW_MS {
            return Err(IntroductionRefusal::Invalid);
        }
        validate_name(&wire.device_name).map_err(|_| IntroductionRefusal::Invalid)?;
        validate_platform(DeviceKind::Phone, &wire.platform)
            .map_err(|_| IntroductionRefusal::Invalid)?;
        match self.connections.current_connection().await {
            Ok(Some((_, connection))) if connection.account().user_id() == claims.user_id => {}
            Ok(_) => return Err(IntroductionRefusal::NotThisAccount),
            Err(_) => return Err(IntroductionRefusal::Unavailable),
        }
        Ok(VerifiedIntroduction::new(
            wire.phone_key,
            wire.device_name.clone(),
            wire.platform.clone(),
            wire.attempt,
            message.token_digest(),
        ))
    }
}

impl IntroductionVerifier for CloudIntroductionVerifier {
    fn verify<'a>(
        &'a self,
        wire: &'a AccountIntroduction,
        gateway_key: [u8; 32],
        device_key: DeviceKey,
        now_ms: u64,
    ) -> PortFuture<'a, VerifiedIntroduction, IntroductionRefusal> {
        Box::pin(self.check(wire, gateway_key, device_key, now_ms))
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
                IntroductionAuditOutcome::Introduced {
                    invitation,
                    phone_key,
                } => {
                    let invitation = encode_hex(invitation.bytes());
                    (
                        format!("introduce-{invitation}"),
                        CloudAuditEvent::PhoneIntroduced {
                            invitation,
                            short_fingerprint: short_fingerprint_of(phone_key),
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
