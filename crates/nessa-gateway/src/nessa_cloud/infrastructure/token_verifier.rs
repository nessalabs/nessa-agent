use base64::Engine as _;
use nessa_protocol::relay::RelayAddress;
use ring::signature::{UnparsedPublicKey, ED25519};
use serde::Deserialize;
use zeroize::Zeroizing;

use super::config::{parse_service_base, NessaCloudConfig};
use crate::nessa_cloud::application::{BundleProblem, CloudTokenVerifier};
use crate::nessa_cloud::domain::{
    AdmissionToken, CloudAccount, CloudTier, GatewayPublicKey, IssuerPublicKey,
    VerifiedCloudConnection,
};

const ADMISSION_CONTEXT: &[u8] = b"nessa-hooks-admission-v1\0";
const MAX_ENCODED_BUNDLE_BYTES: usize = 16 * 1024;

pub struct Ed25519CloudTokenVerifier {
    issuer_key: IssuerPublicKey,
    expected_hooks_origin: String,
}

impl Ed25519CloudTokenVerifier {
    pub fn from_config(config: &NessaCloudConfig) -> Self {
        Self {
            issuer_key: config.issuer_public_key,
            expected_hooks_origin: config.hooks_origin(),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct CallbackBundleWire {
    user_id: String,
    #[serde(default)]
    username: Option<String>,
    #[serde(default)]
    email: Option<String>,
    tier: String,
    expires_at: u64,
    hooks_url: String,
    #[serde(default)]
    relay_url: Option<String>,
    hooks_admission_token: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[allow(dead_code)]
struct SignedPlanLimitsWire {
    max_body_bytes: u64,
    max_header_bytes: u64,
    burst_per_min_per_hook: u64,
    daily_ingest_events: u64,
    daily_egress_bytes: u64,
    max_hooks_per_gateway: u64,
    max_gateways_per_user: u64,
    max_queued_events: u64,
    max_queued_bytes: u64,
    delivery_ttl_secs: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[allow(dead_code)]
struct SignedAdmissionClaimsWire {
    user_id: String,
    gateway_key: String,
    tier: String,
    max_gateways: u64,
    limits: SignedPlanLimitsWire,
    iat: u64,
    exp: u64,
}

impl CloudTokenVerifier for Ed25519CloudTokenVerifier {
    fn verify_callback_bundle(
        &self,
        encoded_bundle: &str,
        expected_gateway: GatewayPublicKey,
        now_seconds: u64,
    ) -> Result<VerifiedCloudConnection, BundleProblem> {
        if encoded_bundle.is_empty() || encoded_bundle.len() > MAX_ENCODED_BUNDLE_BYTES {
            return Err(BundleProblem::Encoding);
        }

        let decoded_bundle = Zeroizing::new(
            base64::engine::general_purpose::URL_SAFE_NO_PAD
                .decode(encoded_bundle)
                .map_err(|_| BundleProblem::Encoding)?,
        );

        let outer: CallbackBundleWire =
            serde_json::from_slice(&decoded_bundle).map_err(|_| BundleProblem::MalformedJson)?;

        let parsed_hooks_url =
            parse_service_base(&outer.hooks_url).map_err(|_| BundleProblem::EndpointMismatch)?;
        let normalized_hooks_origin = parsed_hooks_url.as_str().trim_end_matches('/');
        if normalized_hooks_origin != self.expected_hooks_origin {
            return Err(BundleProblem::EndpointMismatch);
        }

        if let Some(relay_url) = outer.relay_url {
            RelayAddress::try_from(relay_url).map_err(|_| BundleProblem::EndpointMismatch)?;
        }

        let token = AdmissionToken::new(outer.hooks_admission_token)
            .map_err(|_| BundleProblem::Encoding)?;
        let (payload_b64, sig_b64) = token
            .as_str()
            .split_once('.')
            .ok_or(BundleProblem::Encoding)?;

        let payload_bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .decode(payload_b64)
            .map_err(|_| BundleProblem::Encoding)?;
        let sig_bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .decode(sig_b64)
            .map_err(|_| BundleProblem::Encoding)?;
        if sig_bytes.len() != 64 {
            return Err(BundleProblem::Signature);
        }

        let mut signed_message = Vec::with_capacity(ADMISSION_CONTEXT.len() + payload_bytes.len());
        signed_message.extend_from_slice(ADMISSION_CONTEXT);
        signed_message.extend_from_slice(&payload_bytes);

        UnparsedPublicKey::new(&ED25519, self.issuer_key.as_bytes())
            .verify(&signed_message, &sig_bytes)
            .map_err(|_| BundleProblem::Signature)?;

        let claims: SignedAdmissionClaimsWire =
            serde_json::from_slice(&payload_bytes).map_err(|_| BundleProblem::MalformedJson)?;

        let claimed_gateway = GatewayPublicKey::parse_hex(&claims.gateway_key)
            .map_err(|_| BundleProblem::GatewayMismatch)?;
        if claimed_gateway != expected_gateway {
            return Err(BundleProblem::GatewayMismatch);
        }

        if claims.exp <= now_seconds {
            return Err(BundleProblem::Expired);
        }

        if claims.user_id != outer.user_id
            || claims.tier != outer.tier
            || claims.exp != outer.expires_at
        {
            return Err(BundleProblem::ClaimMismatch);
        }

        let tier = CloudTier::parse(&claims.tier).map_err(|_| BundleProblem::Domain)?;
        let account = CloudAccount::new(
            claims.user_id,
            outer.username,
            outer.email,
            tier,
            claims.exp,
        )
        .map_err(|_| BundleProblem::Domain)?;

        VerifiedCloudConnection::new(
            account,
            claimed_gateway,
            normalized_hooks_origin.to_owned(),
            token,
        )
        .map_err(|_| BundleProblem::Domain)
    }
}
