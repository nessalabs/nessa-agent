use std::{
    collections::BTreeMap,
    net::SocketAddr,
    sync::{Arc, Mutex, MutexGuard},
};

use axum::{
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::post,
    Router,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use nessa_aws::sigv4::{self, Request, Signing};
use nessa_secrets::application::{decrypt, encrypt, DataKey, WrapError};
use serde::Deserialize;

pub const ACCESS_KEY: &str = "AKIAFAKEKMSFAKEKMS00";
pub const SECRET_KEY: &str = "fake-kms-secret-never-shown";
pub const REGION: &str = "us-test-1";
const MAX_PLAINTEXT: usize = 4096;
const BLOB_MARK: &[u8] = b"fk1";
const NONCE: usize = 12;
const MAX_SKEW_MINUTES: i64 = 5;
const OUTAGE: (u16, &str) = (500, "KMSInternalException");

#[derive(Default)]
pub struct Service {
    keys: BTreeMap<String, DataKey>,
    forced: Option<(u16, String)>,
    denied: Vec<(String, String)>,
    calls: u64,
}

type Shared = Arc<Mutex<Service>>;

pub struct FakeKms {
    service: Shared,
    address: SocketAddr,
    runtime: Option<tokio::runtime::Runtime>,
}

fn held(service: &Shared) -> MutexGuard<'_, Service> {
    service
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn refused(status: StatusCode, kind: &str) -> Response {
    (
        status,
        [("content-type", "application/x-amz-json-1.1")],
        serde_json::json!({ "__type": kind, "message": kind }).to_string(),
    )
        .into_response()
}

fn answered(body: serde_json::Value) -> Response {
    (
        StatusCode::OK,
        [("content-type", "application/x-amz-json-1.1")],
        body.to_string(),
    )
        .into_response()
}

fn recent(stated: &str) -> bool {
    let now = nessa_timer::clock::wall_now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|since| i64::try_from(since.as_secs()).ok())
        .unwrap_or_default();
    (-MAX_SKEW_MINUTES..=MAX_SKEW_MINUTES).any(|minutes| {
        sigv4::amz_date(now + minutes * 60)
            .is_some_and(|near| stated.len() == near.len() && stated.get(..13) == near.get(..13))
    })
}

fn signed(headers: &HeaderMap, body: &[u8]) -> bool {
    let header = |name: &str| headers.get(name).and_then(|value| value.to_str().ok());
    let Some(authorization) = header("authorization") else {
        return false;
    };
    let Some(names) = authorization
        .split("SignedHeaders=")
        .nth(1)
        .and_then(|rest| rest.split(',').next())
    else {
        return false;
    };
    let mut listed = Vec::new();
    for name in names.split(';') {
        match header(name) {
            Some(value) => listed.push((name, value)),
            None => return false,
        }
    }
    let required = ["content-type", "host", "x-amz-date", "x-amz-target"];
    if header("content-type") != Some("application/x-amz-json-1.1") {
        return false;
    }
    if !required
        .iter()
        .all(|name| listed.iter().any(|(listed, _)| listed == name))
    {
        return false;
    }
    let Some(amz_date) = header("x-amz-date").filter(|stated| recent(stated)) else {
        return false;
    };
    let expected = sigv4::authorization(
        &Signing {
            access_key: ACCESS_KEY,
            secret_key: SECRET_KEY,
            region: REGION,
            service: "kms",
            amz_date,
        },
        &Request {
            method: "POST",
            path: "/",
            query: "",
            headers: &listed,
            payload: body,
        },
    );
    expected == authorization
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct Call {
    key_id: String,
    #[serde(default)]
    encryption_context: BTreeMap<String, String>,
    plaintext: Option<String>,
    ciphertext_blob: Option<String>,
}

fn address(context: &BTreeMap<String, String>) -> Vec<u8> {
    let mut bytes = Vec::new();
    for field in context.iter().flat_map(|(name, value)| [name, value]) {
        bytes.extend_from_slice(&(field.len() as u64).to_be_bytes());
        bytes.extend_from_slice(field.as_bytes());
    }
    bytes
}

fn sealed(key_id: &str, master: &DataKey, call: &Call, plain: &[u8]) -> Result<Vec<u8>, WrapError> {
    let (nonce, text) = encrypt(master, &address(&call.encryption_context), plain)?;
    let name = key_id.as_bytes();
    let mut blob = BLOB_MARK.to_vec();
    blob.extend_from_slice(&(name.len() as u16).to_be_bytes());
    blob.extend_from_slice(name);
    blob.extend_from_slice(&nonce);
    blob.extend_from_slice(&text);
    Ok(blob)
}

fn parts(blob: &[u8]) -> Option<(&str, &[u8], &[u8])> {
    let rest = blob.strip_prefix(BLOB_MARK)?;
    let length = usize::from(u16::from_be_bytes(rest.get(..2)?.try_into().ok()?));
    let name = std::str::from_utf8(rest.get(2..2 + length)?).ok()?;
    let rest = rest.get(2 + length..)?;
    (rest.len() > NONCE).then(|| (name, &rest[..NONCE], &rest[NONCE..]))
}

async fn serve(State(service): State<Shared>, headers: HeaderMap, body: Bytes) -> Response {
    let mut service = held(&service);
    service.calls += 1;
    if let Some((status, kind)) = &service.forced {
        return refused(
            StatusCode::from_u16(*status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
            kind,
        );
    }
    if !signed(&headers, &body) {
        return refused(StatusCode::BAD_REQUEST, "InvalidSignatureException");
    }
    let invalid = || refused(StatusCode::BAD_REQUEST, "ValidationException");
    let Ok(call) = serde_json::from_slice::<Call>(&body) else {
        return invalid();
    };
    let target = headers
        .get("x-amz-target")
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    match (target, &call.plaintext, &call.ciphertext_blob) {
        ("TrentService.Encrypt", Some(plain), None) => {
            let Some(master) = service.keys.get(&call.key_id) else {
                return refused(StatusCode::BAD_REQUEST, "NotFoundException");
            };
            let Ok(plain) = STANDARD.decode(plain) else {
                return invalid();
            };
            if plain.is_empty() || plain.len() > MAX_PLAINTEXT {
                return invalid();
            }
            match sealed(&call.key_id, master, &call, &plain) {
                Ok(blob) => answered(serde_json::json!({
                    "CiphertextBlob": STANDARD.encode(blob),
                    "KeyId": call.key_id,
                    "EncryptionAlgorithm": "SYMMETRIC_DEFAULT",
                })),
                Err(_) => refused(StatusCode::INTERNAL_SERVER_ERROR, "KMSInternalException"),
            }
        }
        ("TrentService.Decrypt", None, Some(blob)) => {
            let damaged = || refused(StatusCode::BAD_REQUEST, "InvalidCiphertextException");
            let Ok(blob) = STANDARD.decode(blob) else {
                return invalid();
            };
            let Some((name, nonce, text)) = parts(&blob) else {
                return damaged();
            };
            let Some(master) = service.keys.get(name) else {
                return damaged();
            };
            if name != call.key_id {
                return refused(StatusCode::BAD_REQUEST, "IncorrectKeyException");
            }
            let denied = service.denied.iter().any(|(name, value)| {
                call.encryption_context
                    .get(name)
                    .is_some_and(|found| found == value)
            });
            if denied {
                return refused(StatusCode::BAD_REQUEST, "AccessDeniedException");
            }
            match decrypt(master, &address(&call.encryption_context), nonce, text) {
                Ok(plain) => answered(serde_json::json!({
                    "Plaintext": STANDARD.encode(plain.as_slice()),
                    "KeyId": call.key_id,
                    "EncryptionAlgorithm": "SYMMETRIC_DEFAULT",
                })),
                Err(_) => damaged(),
            }
        }
        _ => invalid(),
    }
}

async fn switch(State(service): State<Shared>, body: Bytes) -> Response {
    let mut service = held(&service);
    match body.as_ref() {
        b"down" => service.forced = Some((OUTAGE.0, OUTAGE.1.to_owned())),
        b"up" => service.forced = None,
        b"calls" => {}
        _ => return StatusCode::BAD_REQUEST.into_response(),
    }
    (StatusCode::OK, service.calls.to_string()).into_response()
}

impl FakeKms {
    pub fn start(port: u16) -> std::io::Result<Self> {
        let service = Shared::default();
        let listener = std::net::TcpListener::bind(("127.0.0.1", port))?;
        listener.set_nonblocking(true)?;
        let address = listener.local_addr()?;
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .thread_name("nessa-fake-kms")
            .enable_all()
            .build()?;
        let router = Router::new()
            .route("/", post(serve))
            .route("/__fake/switch", post(switch))
            .with_state(Arc::clone(&service));
        runtime.spawn(async move {
            if let Ok(listener) = tokio::net::TcpListener::from_std(listener) {
                let _ = axum::serve(listener, router).await;
            }
        });
        Ok(Self {
            service,
            address,
            runtime: Some(runtime),
        })
    }

    pub fn endpoint(&self) -> String {
        format!("http://{}", self.address)
    }

    pub fn add_key(&self, key_id: &str) -> Result<(), WrapError> {
        held(&self.service)
            .keys
            .insert(key_id.to_owned(), DataKey::generate()?);
        Ok(())
    }

    pub fn set_down(&self, down: bool) {
        held(&self.service).forced = down.then(|| (OUTAGE.0, OUTAGE.1.to_owned()));
    }

    pub fn answer_every_call(&self, status: u16, kind: &str) {
        held(&self.service).forced = Some((status, kind.to_owned()));
    }

    pub fn deny_decrypt(&self, name: &str, value: &str) {
        held(&self.service)
            .denied
            .push((name.to_owned(), value.to_owned()));
    }

    pub fn calls(&self) -> u64 {
        held(&self.service).calls
    }
}

impl Drop for FakeKms {
    fn drop(&mut self) {
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_background();
        }
    }
}
