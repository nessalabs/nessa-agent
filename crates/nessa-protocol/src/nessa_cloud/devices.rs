use super::{
    hex::{decode_hex_32, decode_hex_64, encode_hex},
    signature::verify_ed25519,
};
use nessa_auth::adapters::pairing::{device_record_native_message, verify_device_record_native};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const RECORD_CONTEXT: &[u8] = b"nessa-device-record-v1\0";
pub const REQUEST_CONTEXT: &[u8] = b"nessa-devices-req-v1\0";
pub const INTRODUCE_CONTEXT: &[u8] = b"nessa-phone-introduce-v1\0";
pub const DEVICE_INTRODUCE_CONTEXT: &[u8] = b"nessa-device-introduce-v1\0";
pub use nessa_auth::adapters::pairing::DEVICE_RECORD_NATIVE_CONTEXT;

pub const MAX_NAME_BYTES: usize = 64;
pub const MAX_RELAY_BYTES: usize = 255;
pub const MAX_SEQ: u64 = (1 << 53) - 1;
pub const PHONE_PLATFORM: &str = "ios";
pub const GATEWAY_PLATFORMS: [&str; 3] = ["macos", "linux", "windows"];
pub const SELF_PATH: &str = "/v1/devices/self";
pub const LIST_PATH: &str = "/v1/devices";
pub const NONCE_BYTES_MAX: usize = 64;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
#[repr(u8)]
pub enum DeviceKind {
    Gateway = 1,
    Phone = 2,
}

impl DeviceKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Gateway => "gateway",
            Self::Phone => "phone",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RecordProblem {
    Name,
    Platform,
    Relay,
    NativeKey,
    Seq,
    TooLong,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeviceRecord {
    pub kind: DeviceKind,
    pub user_id: String,
    pub account_key: [u8; 32],
    pub native_key: Option<[u8; 32]>,
    pub seq: u64,
    pub issued_at_ms: u64,
    pub name: String,
    pub platform: String,
    pub relay: Option<String>,
}

impl DeviceRecord {
    pub fn validate(&self) -> Result<(), RecordProblem> {
        validate_name(&self.name)?;
        validate_platform(self.kind, &self.platform)?;
        match (self.kind, &self.relay, self.native_key) {
            (DeviceKind::Gateway, Some(relay), Some(_)) => validate_relay(relay)?,
            (DeviceKind::Gateway, None, _) => return Err(RecordProblem::Relay),
            (DeviceKind::Gateway, Some(_), None) => return Err(RecordProblem::NativeKey),
            (DeviceKind::Phone, None, None) => {}
            (DeviceKind::Phone, Some(_), _) => return Err(RecordProblem::Relay),
            (DeviceKind::Phone, None, Some(_)) => return Err(RecordProblem::NativeKey),
        }
        if self.seq == 0 || self.seq > MAX_SEQ {
            return Err(RecordProblem::Seq);
        }
        Ok(())
    }

    pub fn message(&self) -> Result<Vec<u8>, RecordProblem> {
        let mut message = Vec::with_capacity(RECORD_CONTEXT.len() + 128 + self.name.len());
        message.extend_from_slice(RECORD_CONTEXT);
        message.push(self.kind as u8);
        push_str16(&mut message, &self.user_id)?;
        message.extend_from_slice(&self.account_key);
        message.extend_from_slice(&self.native_key.unwrap_or([0; 32]));
        message.extend_from_slice(&self.seq.to_be_bytes());
        message.extend_from_slice(&self.issued_at_ms.to_be_bytes());
        push_str16(&mut message, &self.name)?;
        push_str16(&mut message, &self.platform)?;
        push_str16(&mut message, self.relay.as_deref().unwrap_or(""))?;
        Ok(message)
    }

    pub fn digest(&self) -> Result<[u8; 32], RecordProblem> {
        Ok(Sha256::digest(self.message()?).into())
    }

    pub fn verify_account_signature(&self, signature: &[u8; 64]) -> bool {
        self.message()
            .is_ok_and(|message| verify_ed25519(&self.account_key, &message, signature))
    }

    pub fn verify_native_signature(&self, signature: &[u8; 64]) -> bool {
        match (self.native_key, self.digest()) {
            (Some(native_key), Ok(digest)) => {
                verify_device_record_native(&native_key, &digest, signature)
            }
            _ => false,
        }
    }

    pub fn native_message(&self) -> Result<Vec<u8>, RecordProblem> {
        let native_key = self.native_key.ok_or(RecordProblem::NativeKey)?;
        Ok(device_record_native_message(&native_key, &self.digest()?))
    }
}

pub fn validate_name(name: &str) -> Result<(), RecordProblem> {
    if name.is_empty() || name.len() > MAX_NAME_BYTES || name.chars().any(refused_in_name) {
        return Err(RecordProblem::Name);
    }
    Ok(())
}

fn refused_in_name(character: char) -> bool {
    character.is_control()
        || matches!(
            character,
            '\u{2028}' | '\u{2029}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
        )
}

pub fn validate_platform(kind: DeviceKind, platform: &str) -> Result<(), RecordProblem> {
    let allowed = match kind {
        DeviceKind::Gateway => GATEWAY_PLATFORMS.contains(&platform),
        DeviceKind::Phone => platform == PHONE_PLATFORM,
    };
    if allowed {
        Ok(())
    } else {
        Err(RecordProblem::Platform)
    }
}

pub fn validate_relay(relay: &str) -> Result<(), RecordProblem> {
    let (host, port) = relay.rsplit_once(':').ok_or(RecordProblem::Relay)?;
    let port_ok = !port.is_empty()
        && port.len() <= 5
        && !port.starts_with('0')
        && port.bytes().all(|digit| digit.is_ascii_digit())
        && port.parse::<u32>().is_ok_and(|port| port <= 65_535);
    let host_ok = !host.is_empty() && host.split('.').all(valid_label);
    if relay.len() > MAX_RELAY_BYTES || !port_ok || !host_ok {
        return Err(RecordProblem::Relay);
    }
    Ok(())
}

fn valid_label(label: &str) -> bool {
    let bytes = label.as_bytes();
    let edge = |byte: &u8| byte.is_ascii_lowercase() || byte.is_ascii_digit();
    match (bytes.first(), bytes.last()) {
        (Some(first), Some(last)) => {
            edge(first) && edge(last) && bytes.iter().all(|byte| edge(byte) || *byte == b'-')
        }
        _ => false,
    }
}

fn push_str16(message: &mut Vec<u8>, text: &str) -> Result<(), RecordProblem> {
    let length = u16::try_from(text.len()).map_err(|_| RecordProblem::TooLong)?;
    message.extend_from_slice(&length.to_be_bytes());
    message.extend_from_slice(text.as_bytes());
    Ok(())
}

pub fn request_message(
    method: &str,
    path_and_query: &str,
    timestamp_seconds: u64,
    nonce: &str,
    body: &[u8],
) -> Vec<u8> {
    let mut message = Vec::with_capacity(
        REQUEST_CONTEXT.len() + method.len() + path_and_query.len() + nonce.len() + 51,
    );
    message.extend_from_slice(REQUEST_CONTEXT);
    message.extend_from_slice(method.as_bytes());
    message.push(0);
    message.extend_from_slice(path_and_query.as_bytes());
    message.push(0);
    message.extend_from_slice(&timestamp_seconds.to_be_bytes());
    message.extend_from_slice(nonce.as_bytes());
    message.push(0);
    message.extend_from_slice(&Sha256::digest(body));
    message
}

pub fn valid_nonce(nonce: &str) -> bool {
    !nonce.is_empty()
        && nonce.len() <= NONCE_BYTES_MAX
        && nonce
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IntroductionMessage<'a> {
    pub native_key: [u8; 32],
    pub device_key: [u8; 32],
    pub attempt: [u8; 16],
    pub issued_at_ms: u64,
    pub phone_token: &'a str,
    pub device_name: &'a str,
    pub platform: &'a str,
}

impl IntroductionMessage<'_> {
    pub fn bytes(&self) -> Result<Vec<u8>, RecordProblem> {
        let mut message = Vec::with_capacity(
            INTRODUCE_CONTEXT.len() + 128 + self.device_name.len() + self.platform.len(),
        );
        message.extend_from_slice(INTRODUCE_CONTEXT);
        message.extend_from_slice(&self.native_key);
        message.extend_from_slice(&self.device_key);
        message.extend_from_slice(&self.attempt);
        message.extend_from_slice(&self.issued_at_ms.to_be_bytes());
        message.extend_from_slice(&self.token_digest());
        push_str16(&mut message, self.device_name)?;
        push_str16(&mut message, self.platform)?;
        Ok(message)
    }

    pub fn token_digest(&self) -> [u8; 32] {
        Sha256::digest(self.phone_token.as_bytes()).into()
    }

    pub fn verify(&self, phone_key: &[u8; 32], signature: &[u8; 64]) -> bool {
        self.bytes()
            .is_ok_and(|message| verify_ed25519(phone_key, &message, signature))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DeviceIntroductionMessage<'a> {
    pub native_key: [u8; 32],
    pub device_key: [u8; 32],
    pub attempt: [u8; 16],
    pub issued_at_ms: u64,
    pub account: &'a str,
    pub device: &'a str,
    pub sign_in: &'a str,
    pub device_name: &'a str,
    pub platform: &'a str,
}

impl DeviceIntroductionMessage<'_> {
    pub fn bytes(&self) -> Result<Vec<u8>, RecordProblem> {
        let mut message = DEVICE_INTRODUCE_CONTEXT.to_vec();
        message.extend_from_slice(&self.native_key);
        message.extend_from_slice(&self.device_key);
        message.extend_from_slice(&self.attempt);
        message.extend_from_slice(&self.issued_at_ms.to_be_bytes());
        for text in [
            self.account,
            self.device,
            self.sign_in,
            self.device_name,
            self.platform,
        ] {
            push_str16(&mut message, text)?;
        }
        Ok(message)
    }

    pub fn digest(&self) -> Result<[u8; 32], RecordProblem> {
        Ok(Sha256::digest(self.bytes()?).into())
    }

    pub fn verify(&self, signing: &[u8; 32], signature: &[u8; 64]) -> bool {
        self.bytes()
            .is_ok_and(|message| verify_ed25519(signing, &message, signature))
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct DeviceRecordBody {
    pub kind: DeviceKind,
    pub seq: u64,
    pub issued_at_ms: u64,
    pub name: String,
    pub platform: String,
    pub relay: Option<String>,
    pub native_key: Option<String>,
    pub account_signature: String,
    pub native_signature: Option<String>,
}

impl DeviceRecordBody {
    pub fn from_signed(
        record: &DeviceRecord,
        account_signature: &[u8; 64],
        native_signature: Option<&[u8; 64]>,
    ) -> Self {
        Self {
            kind: record.kind,
            seq: record.seq,
            issued_at_ms: record.issued_at_ms,
            name: record.name.clone(),
            platform: record.platform.clone(),
            relay: record.relay.clone(),
            native_key: record.native_key.map(|key| encode_hex(&key)),
            account_signature: encode_hex(account_signature),
            native_signature: native_signature.map(|signature| encode_hex(signature)),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedDevice {
    pub kind: DeviceKind,
    pub account_key: String,
    pub native_key: Option<String>,
    pub seq: u64,
    pub issued_at_ms: u64,
    pub name: String,
    pub platform: String,
    pub relay: Option<String>,
    pub account_signature: String,
    pub native_signature: Option<String>,
    pub attestation: String,
    pub updated_at: u64,
}

impl ListedDevice {
    pub fn record(&self, user_id: &str) -> Option<(DeviceRecord, [u8; 64], Option<[u8; 64]>)> {
        let native_key = match &self.native_key {
            Some(hex) => Some(decode_hex_32(hex)?),
            None => None,
        };
        let native_signature = match &self.native_signature {
            Some(hex) => Some(decode_hex_64(hex)?),
            None => None,
        };
        let record = DeviceRecord {
            kind: self.kind,
            user_id: user_id.to_owned(),
            account_key: decode_hex_32(&self.account_key)?,
            native_key,
            seq: self.seq,
            issued_at_ms: self.issued_at_ms,
            name: self.name.clone(),
            platform: self.platform.clone(),
            relay: self.relay.clone(),
        };
        Some((
            record,
            decode_hex_64(&self.account_signature)?,
            native_signature,
        ))
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListDevicesResponse {
    pub ok: bool,
    pub devices: Vec<ListedDevice>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PutDeviceResponse {
    pub ok: bool,
    pub seq: u64,
    pub expires_at: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DirectoryErrorBody {
    pub ok: bool,
    pub code: String,
    #[serde(default)]
    pub error: String,
    #[serde(default)]
    pub current_seq: Option<u64>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DirectoryErrorCode {
    InvalidRequest,
    TokenRejected,
    SignatureRejected,
    StaleRequest,
    Forbidden,
    MaxDevicesReached,
    NotFound,
    StaleSeq,
    PayloadTooLarge,
    RateLimited,
    GlobalCapReached,
    Unavailable,
}

impl DirectoryErrorCode {
    pub fn parse(code: &str) -> Option<Self> {
        Some(match code {
            "invalid_request" => Self::InvalidRequest,
            "token_rejected" => Self::TokenRejected,
            "signature_rejected" => Self::SignatureRejected,
            "stale_request" => Self::StaleRequest,
            "forbidden" => Self::Forbidden,
            "max_devices_reached" => Self::MaxDevicesReached,
            "not_found" => Self::NotFound,
            "stale_seq" => Self::StaleSeq,
            "payload_too_large" => Self::PayloadTooLarge,
            "rate_limited" => Self::RateLimited,
            "global_cap_reached" => Self::GlobalCapReached,
            "unavailable" => Self::Unavailable,
            _ => return None,
        })
    }
}

pub mod headers {
    pub const DEVICE_KIND: &str = "x-nessa-device-kind";
    pub const KEY: &str = "x-nessa-key";
    pub const TIMESTAMP: &str = "x-nessa-timestamp";
    pub const NONCE: &str = "x-nessa-nonce";
    pub const SIGNATURE: &str = "x-nessa-signature";
}
