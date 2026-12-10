use super::kept::Kept;
use super::ports::{
    CloudEntropy, DirectoryAnswer, DirectoryHttp, DirectoryMethod, DirectoryRequest,
};
use crate::nessa_cloud::domain::CloudFailure;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use nessa_protocol::nessa_cloud::{
    devices::{
        headers, request_message, valid_nonce, DeviceKind, DirectoryErrorBody, DirectoryErrorCode,
        ListDevicesResponse, PutDeviceResponse, LIST_PATH, SELF_PATH,
    },
    encode_hex,
};
use serde::de::DeserializeOwned;
use url::Url;

const NONCE_BYTES: usize = 16;
const GATEWAYS_QUERY: &str = "kind=gateway";
const TOO_MANY_REQUESTS: u16 = 429;

/// How a PUT ended: stored at a sequence number, or refused as stale with
/// the directory's current one.
pub(super) enum PutOutcome {
    Stored,
    Stale(u64),
}

/// The phone's signed client for the device directory (spec section 3.5):
/// every request carries the phone token, the phone key, a timestamp, a
/// fresh nonce and the key's signature over the canonical request message.
pub(super) struct SignedDirectory<'a> {
    pub(super) http: &'a dyn DirectoryHttp,
    pub(super) entropy: &'a dyn CloudEntropy,
    pub(super) base: &'a Url,
}

impl SignedDirectory<'_> {
    pub(super) fn put_self(
        &self,
        kept: &Kept,
        body: Vec<u8>,
        now_s: u64,
    ) -> Result<PutOutcome, CloudFailure> {
        let answer = self.send(kept, DirectoryMethod::Put, SELF_PATH, None, body, now_s)?;
        if succeeded(&answer) {
            let _: PutDeviceResponse = parse(&answer)?;
            return Ok(PutOutcome::Stored);
        }
        match refusal(&answer) {
            (Some(DirectoryErrorCode::StaleSeq), Some(current)) => Ok(PutOutcome::Stale(current)),
            (code, _) => Err(failure(answer.status, code)),
        }
    }

    pub(super) fn delete_self(&self, kept: &Kept, now_s: u64) -> Result<(), CloudFailure> {
        let answer = self.send(
            kept,
            DirectoryMethod::Delete,
            SELF_PATH,
            None,
            Vec::new(),
            now_s,
        )?;
        if succeeded(&answer) {
            return Ok(());
        }
        Err(failure(answer.status, refusal(&answer).0))
    }

    pub(super) fn list_gateways(
        &self,
        kept: &Kept,
        now_s: u64,
    ) -> Result<ListDevicesResponse, CloudFailure> {
        let answer = self.send(
            kept,
            DirectoryMethod::Get,
            LIST_PATH,
            Some(GATEWAYS_QUERY),
            Vec::new(),
            now_s,
        )?;
        if succeeded(&answer) {
            return parse(&answer);
        }
        Err(failure(answer.status, refusal(&answer).0))
    }

    fn send(
        &self,
        kept: &Kept,
        method: DirectoryMethod,
        path: &str,
        query: Option<&str>,
        body: Vec<u8>,
        now_s: u64,
    ) -> Result<DirectoryAnswer, CloudFailure> {
        let mut url = self
            .base
            .join(path.trim_start_matches('/'))
            .map_err(|_| CloudFailure::InvalidAnswer)?;
        url.set_query(query);
        let signed_path = match url.query() {
            Some(query) => format!("{}?{query}", url.path()),
            None => url.path().to_owned(),
        };
        let nonce = self.nonce()?;
        let signature = kept.key.sign(&request_message(
            method.as_str(),
            &signed_path,
            now_s,
            &nonce,
            &body,
        ));
        let mut headers = vec![
            (
                "authorization",
                format!("Bearer {}", kept.account.phone_token()),
            ),
            (headers::DEVICE_KIND, DeviceKind::Phone.as_str().to_owned()),
            (headers::KEY, kept.key.public_hex()),
            (headers::TIMESTAMP, now_s.to_string()),
            (headers::NONCE, nonce),
            (headers::SIGNATURE, encode_hex(&signature)),
        ];
        if method == DirectoryMethod::Put {
            headers.push(("content-type", "application/json".to_owned()));
        }
        self.http.send(&DirectoryRequest {
            method,
            url,
            headers,
            body,
        })
    }

    fn nonce(&self) -> Result<String, CloudFailure> {
        let mut bytes = [0; NONCE_BYTES];
        self.entropy.fill(&mut bytes)?;
        let nonce = URL_SAFE_NO_PAD.encode(bytes);
        if valid_nonce(&nonce) {
            Ok(nonce)
        } else {
            Err(CloudFailure::InvalidAnswer)
        }
    }
}

fn succeeded(answer: &DirectoryAnswer) -> bool {
    (200..300).contains(&answer.status)
}

fn parse<T: DeserializeOwned>(answer: &DirectoryAnswer) -> Result<T, CloudFailure> {
    serde_json::from_slice(&answer.body).map_err(|_| CloudFailure::InvalidAnswer)
}

fn refusal(answer: &DirectoryAnswer) -> (Option<DirectoryErrorCode>, Option<u64>) {
    match serde_json::from_slice::<DirectoryErrorBody>(&answer.body) {
        Ok(body) => (DirectoryErrorCode::parse(&body.code), body.current_seq),
        Err(_) => (None, None),
    }
}

/// What a refusal means to the phone (spec section 3.7). The code decides
/// where there is one; otherwise the status does.
pub(super) fn failure(status: u16, code: Option<DirectoryErrorCode>) -> CloudFailure {
    match code {
        Some(DirectoryErrorCode::TokenRejected) => CloudFailure::SignedOut,
        Some(DirectoryErrorCode::RateLimited) => CloudFailure::RateLimited,
        Some(DirectoryErrorCode::GlobalCapReached | DirectoryErrorCode::Unavailable) => {
            CloudFailure::Unavailable
        }
        Some(DirectoryErrorCode::Forbidden | DirectoryErrorCode::MaxDevicesReached) => {
            CloudFailure::Refused
        }
        Some(
            DirectoryErrorCode::InvalidRequest
            | DirectoryErrorCode::SignatureRejected
            | DirectoryErrorCode::StaleRequest
            | DirectoryErrorCode::NotFound
            | DirectoryErrorCode::StaleSeq
            | DirectoryErrorCode::PayloadTooLarge,
        ) => CloudFailure::InvalidAnswer,
        None if status == TOO_MANY_REQUESTS => CloudFailure::RateLimited,
        None if status >= 500 => CloudFailure::Unavailable,
        None => CloudFailure::InvalidAnswer,
    }
}
