use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use base64::Engine as _;
use nessa_auth::application::ports::Clock;
use nessa_protocol::nessa_cloud::{
    devices::{
        headers, request_message, DeviceKind, DeviceRecord, DeviceRecordBody, DirectoryErrorBody,
        ListDevicesResponse, ListedDevice, PutDeviceResponse, LIST_PATH, SELF_PATH,
    },
    encode_hex,
};
use url::Url;
use zeroize::Zeroizing;

use crate::nessa_cloud::directory::application::{DevicesControlClient, DevicesError};
use crate::nessa_cloud::domain::AdmissionToken;
use crate::nessa_cloud::infrastructure::{parse_service_base, CloudGatewayIdentity};

const MAX_RESPONSE_BYTES: usize = 16 * 1024;
const MAX_LIST_BYTES: usize = 256 * 1024;

pub struct SignedDevicesHttpClient {
    http: reqwest::Client,
    identity: Arc<CloudGatewayIdentity>,
    clock: Arc<dyn Clock>,
}

impl SignedDevicesHttpClient {
    pub fn new(
        identity: Arc<CloudGatewayIdentity>,
        clock: Arc<dyn Clock>,
    ) -> Result<Self, DevicesError> {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let http = reqwest::Client::builder()
            .user_agent("Nessa-Devices-Client")
            .timeout(Duration::from_secs(15))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|_| DevicesError::Offline)?;
        Ok(Self {
            http,
            identity,
            clock,
        })
    }

    fn request(
        &self,
        method: reqwest::Method,
        url: Url,
        token: &AdmissionToken,
        body: Vec<u8>,
    ) -> Result<reqwest::RequestBuilder, DevicesError> {
        let path = match url.query() {
            Some(query) => format!("{}?{query}", url.path()),
            None => url.path().to_owned(),
        };
        let timestamp = self.clock.unix_milliseconds() / 1000;
        let nonce = nonce()?;
        let message = request_message(method.as_str(), &path, timestamp, &nonce, &body);
        let signature = encode_hex(&self.identity.sign(&message));
        let mut request = self
            .http
            .request(method, url)
            .header("authorization", format!("Bearer {}", token.as_str()))
            .header(headers::DEVICE_KIND, DeviceKind::Gateway.as_str())
            .header(headers::KEY, self.identity.public_key().to_hex())
            .header(headers::TIMESTAMP, timestamp.to_string())
            .header(headers::NONCE, nonce)
            .header(headers::SIGNATURE, signature);
        if !body.is_empty() {
            request = request
                .header("content-type", "application/json")
                .body(body);
        }
        Ok(request)
    }

    pub async fn gateways(
        &self,
        devices_url: &str,
        token: &AdmissionToken,
    ) -> Result<Vec<ListedDevice>, DevicesError> {
        let mut url = service_url(devices_url, LIST_PATH)?;
        url.set_query(Some("kind=gateway"));
        let response = self
            .request(reqwest::Method::GET, url, token, Vec::new())?
            .send()
            .await
            .map_err(|_| DevicesError::Offline)?;
        let status = response.status().as_u16();
        let bytes = bounded(response, MAX_LIST_BYTES).await?;
        if status != 200 {
            return Err(refusal(status, &bytes));
        }
        match serde_json::from_slice::<ListDevicesResponse>(&bytes) {
            Ok(listed) if listed.ok => Ok(listed.devices),
            _ => Err(DevicesError::InvalidResponse),
        }
    }
}

#[async_trait]
impl DevicesControlClient for SignedDevicesHttpClient {
    async fn put_record(
        &self,
        devices_url: &str,
        token: &AdmissionToken,
        record: &DeviceRecord,
        native_signature: &[u8; 64],
    ) -> Result<u64, DevicesError> {
        let message = record
            .message()
            .map_err(|_| DevicesError::Refused("invalid_request"))?;
        let account_signature = self.identity.sign(&message);
        let body = serde_json::to_vec(&DeviceRecordBody::from_signed(
            record,
            &account_signature,
            Some(native_signature),
        ))
        .map_err(|_| DevicesError::InvalidResponse)?;
        let response = self
            .request(
                reqwest::Method::PUT,
                service_url(devices_url, SELF_PATH)?,
                token,
                body,
            )?
            .send()
            .await
            .map_err(|_| DevicesError::Offline)?;
        let status = response.status().as_u16();
        let bytes = bounded(response, MAX_RESPONSE_BYTES).await?;
        if status == 200 {
            let parsed: PutDeviceResponse =
                serde_json::from_slice(&bytes).map_err(|_| DevicesError::InvalidResponse)?;
            return if parsed.ok {
                Ok(parsed.seq)
            } else {
                Err(DevicesError::InvalidResponse)
            };
        }
        Err(refusal(status, &bytes))
    }

    async fn delete_record(
        &self,
        devices_url: &str,
        token: &AdmissionToken,
    ) -> Result<(), DevicesError> {
        let response = self
            .request(
                reqwest::Method::DELETE,
                service_url(devices_url, SELF_PATH)?,
                token,
                Vec::new(),
            )?
            .send()
            .await
            .map_err(|_| DevicesError::Offline)?;
        let status = response.status().as_u16();
        let bytes = bounded(response, MAX_RESPONSE_BYTES).await?;
        if status == 204 || status == 200 {
            return Ok(());
        }
        Err(refusal(status, &bytes))
    }
}

fn service_url(devices_url: &str, path: &str) -> Result<Url, DevicesError> {
    parse_service_base(devices_url)
        .ok()
        .and_then(|base| base.join(path.trim_start_matches('/')).ok())
        .ok_or(DevicesError::Refused("invalid_request"))
}

fn refusal(status: u16, body: &[u8]) -> DevicesError {
    let parsed = serde_json::from_slice::<DirectoryErrorBody>(body).ok();
    match parsed {
        Some(DirectoryErrorBody {
            code,
            current_seq: Some(current),
            ..
        }) if status == 409 && code == "stale_seq" => DevicesError::StaleSeq { current },
        Some(body) => DevicesError::Refused(code_slug(&body.code)),
        None if status >= 500 => DevicesError::Offline,
        None => DevicesError::InvalidResponse,
    }
}

fn code_slug(code: &str) -> &'static str {
    match code {
        "invalid_request" => "invalid_request",
        "token_rejected" => "token_rejected",
        "signature_rejected" => "signature_rejected",
        "stale_request" => "stale_request",
        "forbidden" => "forbidden",
        "max_devices_reached" => "max_devices_reached",
        "not_found" => "not_found",
        "stale_seq" => "stale_seq",
        "payload_too_large" => "payload_too_large",
        "rate_limited" => "rate_limited",
        "global_cap_reached" => "global_cap_reached",
        "unavailable" => "unavailable",
        _ => "unknown",
    }
}

async fn bounded(mut response: reqwest::Response, most: usize) -> Result<Vec<u8>, DevicesError> {
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| DevicesError::Offline)? {
        if chunk.len() > most - bytes.len() {
            return Err(DevicesError::InvalidResponse);
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

fn nonce() -> Result<String, DevicesError> {
    let mut bytes = Zeroizing::new([0u8; 16]);
    getrandom::fill(bytes.as_mut()).map_err(|_| DevicesError::Offline)?;
    Ok(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes.as_ref()))
}
