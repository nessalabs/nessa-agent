use base64::Engine as _;
use nessa_protocol::nessa_cloud::tokens::{verify_admission_token, TokenProblem};
use nessa_protocol::relay::RelayAddress;
use serde::Deserialize;
use zeroize::Zeroizing;

use super::config::{parse_service_base, NessaCloudConfig};
use crate::nessa_cloud::application::{BundleProblem, CloudTokenVerifier};
use crate::nessa_cloud::domain::{
    AdmissionToken, CloudAccount, CloudTier, GatewayPublicKey, IssuerPublicKey,
    VerifiedCloudConnection,
};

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
        let claims = verify_admission_token(token.as_str(), self.issuer_key.as_bytes()).map_err(
            |problem| match problem {
                TokenProblem::Encoding => BundleProblem::Encoding,
                TokenProblem::Signature => BundleProblem::Signature,
                TokenProblem::MalformedJson => BundleProblem::MalformedJson,
            },
        )?;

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
