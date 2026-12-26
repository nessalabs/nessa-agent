use std::{
    collections::BTreeMap,
    sync::{mpsc, Arc},
    time::Duration,
};

use base64::{engine::general_purpose::STANDARD, Engine};
use nessa_aws::{
    transport::{SendError, SignedCalls},
    AwsCredentials,
};
use nessa_secrets::{
    application::{DataKey, KeyWrap, WrapContext, WrapError},
    ScopeClass,
};
use serde::Deserialize;
use zeroize::Zeroizing;

pub const DEFAULT_CALL_TIMEOUT: Duration = Duration::from_secs(10);
const SERVICE: &str = "kms";
const CONTENT_TYPE: &str = "application/x-amz-json-1.1";
const ENCRYPT: &str = "TrentService.Encrypt";
const DECRYPT: &str = "TrentService.Decrypt";
const ATTEMPTS: usize = 2;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KmsConfig {
    pub region: String,
    pub endpoint: Option<String>,
    pub call_timeout: Duration,
}

pub struct Kms {
    runtime: Option<tokio::runtime::Runtime>,
    calls: Arc<Calls>,
}

struct Calls {
    post: SignedCalls,
}

fn plain(text: &str, allowed: &[u8]) -> bool {
    !text.is_empty()
        && text.len() <= 2048
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || allowed.contains(&byte))
}

fn invalid(what: &str) -> WrapError {
    WrapError::Refused(format!("{what} is not usable"))
}

#[derive(Deserialize)]
struct Failure {
    #[serde(rename = "__type")]
    kind: Option<String>,
}

enum Failed {
    Retry(WrapError),
    Final(WrapError),
}

fn failure(status: u16, body: &[u8]) -> Failed {
    let kind = serde_json::from_slice::<Failure>(body)
        .ok()
        .and_then(|failure| failure.kind)
        .map(|kind| kind.rsplit('#').next().unwrap_or_default().to_owned())
        .filter(|kind| plain(kind, b""))
        .unwrap_or_else(|| format!("status {status}"));
    match kind.as_str() {
        "InvalidCiphertextException" | "IncorrectKeyException" => Failed::Final(
            WrapError::Damaged("the key service did not open it for this address".into()),
        ),
        "ThrottlingException"
        | "KMSInternalException"
        | "DependencyTimeoutException"
        | "KeyUnavailableException"
        | "ServiceUnavailableException"
        | "InternalFailure" => Failed::Retry(WrapError::Unavailable(kind)),
        "ExpiredTokenException" | "RequestExpired" => Failed::Final(WrapError::Unavailable(kind)),
        _ if status >= 500 || status == 429 || status == 408 => {
            Failed::Retry(WrapError::Unavailable(kind))
        }
        _ => Failed::Final(WrapError::Refused(kind)),
    }
}

impl Calls {
    async fn once(&self, target: &'static str, body: &[u8]) -> Result<Vec<u8>, Failed> {
        let answer = self
            .post
            .post(target, CONTENT_TYPE, Some(target), body)
            .await
            .map_err(|error| match error {
                SendError::SignedOut(why) | SendError::Credentials(why) => {
                    Failed::Final(WrapError::Unavailable(why))
                }
                SendError::Clock => Failed::Final(WrapError::Unavailable("no wall clock".into())),
                SendError::NotConnected(kind) | SendError::Lost(kind) => {
                    Failed::Retry(WrapError::Unavailable(kind))
                }
            })?;
        if answer.is_success() {
            Ok(answer.body)
        } else {
            Err(failure(answer.status, &answer.body))
        }
    }

    async fn call(
        &self,
        target: &'static str,
        body: Zeroizing<Vec<u8>>,
    ) -> Result<Vec<u8>, WrapError> {
        let mut last = WrapError::Unavailable("the call was not made".into());
        for _ in 0..ATTEMPTS {
            match self.once(target, &body).await {
                Ok(answer) => return Ok(answer),
                Err(Failed::Final(error)) => return Err(error),
                Err(Failed::Retry(error)) => last = error,
            }
        }
        Err(last)
    }
}

impl Kms {
    pub fn new(
        config: KmsConfig,
        credentials: Arc<dyn AwsCredentials>,
    ) -> Result<Arc<Self>, WrapError> {
        if !plain(&config.region, b"-") {
            return Err(invalid("the KMS region"));
        }
        let endpoint = config
            .endpoint
            .unwrap_or_else(|| format!("https://kms.{}.amazonaws.com", config.region));
        let post = SignedCalls::new(
            SERVICE,
            &endpoint,
            &config.region,
            credentials,
            Duration::from_secs(5),
            config.call_timeout,
        )
        .map_err(|_| invalid("the KMS endpoint"))?;
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .thread_name("nessa-kms")
            .enable_all()
            .build()
            .map_err(|error| WrapError::Unavailable(error.to_string()))?;
        Ok(Arc::new(Self {
            runtime: Some(runtime),
            calls: Arc::new(Calls { post }),
        }))
    }

    pub fn key(self: &Arc<Self>, class: ScopeClass, key_id: &str) -> Result<KmsKeyWrap, WrapError> {
        if !plain(key_id, b"-_:/") {
            return Err(invalid("the KMS key id"));
        }
        Ok(KmsKeyWrap {
            kms: Arc::clone(self),
            class,
            key_id: key_id.to_owned(),
        })
    }

    fn call(&self, target: &'static str, body: Zeroizing<Vec<u8>>) -> Result<Vec<u8>, WrapError> {
        let stopped = || WrapError::Unavailable("the key service runtime stopped".into());
        let runtime = self.runtime.as_ref().ok_or_else(stopped)?;
        let (answer, answered) = mpsc::sync_channel(1);
        let calls = Arc::clone(&self.calls);
        runtime.spawn(async move {
            let _ = answer.send(calls.call(target, body).await);
        });
        answered.recv().map_err(|_| stopped())?
    }
}

impl Drop for Kms {
    fn drop(&mut self) {
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_background();
        }
    }
}

pub struct KmsKeyWrap {
    kms: Arc<Kms>,
    class: ScopeClass,
    key_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Encrypted {
    ciphertext_blob: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Decrypted {
    plaintext: String,
}

const BODY_ROOM: usize = 4096;

#[derive(serde::Serialize)]
struct Ask<'a> {
    #[serde(rename = "KeyId")]
    key_id: &'a str,
    #[serde(rename = "EncryptionContext")]
    context: BTreeMap<&'a str, &'a str>,
    #[serde(flatten)]
    field: BTreeMap<&'a str, &'a str>,
}

fn unreadable() -> WrapError {
    WrapError::Unavailable("the key service's answer was unreadable".into())
}

impl KmsKeyWrap {
    fn body(&self, context: &WrapContext<'_>, field: &str, value: &str) -> Zeroizing<Vec<u8>> {
        let ask = Ask {
            key_id: &self.key_id,
            context: context.pairs().into_iter().collect(),
            field: BTreeMap::from([(field, value)]),
        };
        let mut body = Zeroizing::new(Vec::with_capacity(BODY_ROOM + value.len()));
        if serde_json::to_writer(&mut *body, &ask).is_err() {
            body.clear();
        }
        body
    }
}

impl KeyWrap for KmsKeyWrap {
    fn class(&self) -> ScopeClass {
        self.class
    }

    fn wrap(&self, context: &WrapContext<'_>, key: &DataKey) -> Result<Vec<u8>, WrapError> {
        context.admitted_by(self.class)?;
        let plain = Zeroizing::new(STANDARD.encode(key.expose()));
        let answer = self
            .kms
            .call(ENCRYPT, self.body(context, "Plaintext", &plain))?;
        let answer: Encrypted = serde_json::from_slice(&answer).map_err(|_| unreadable())?;
        STANDARD
            .decode(answer.ciphertext_blob)
            .map_err(|_| unreadable())
    }

    fn unwrap(&self, context: &WrapContext<'_>, wrapped: &[u8]) -> Result<DataKey, WrapError> {
        context.admitted_by(self.class)?;
        let blob = STANDARD.encode(wrapped);
        let answer = Zeroizing::new(
            self.kms
                .call(DECRYPT, self.body(context, "CiphertextBlob", &blob))?,
        );
        let answer: Decrypted = serde_json::from_slice(&answer).map_err(|_| unreadable())?;
        let text = Zeroizing::new(answer.plaintext);
        let bytes = Zeroizing::new(STANDARD.decode(text.as_bytes()).map_err(|_| unreadable())?);
        DataKey::from_bytes(&bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Eq, PartialEq)]
    enum Reads {
        Damaged,
        OutageTriedAgain,
        OutageFinal,
        Refused,
    }

    fn reads(status: u16, kind: &str) -> Reads {
        let body = format!(r#"{{"__type":"com.amazonaws.kms#{kind}"}}"#);
        match failure(status, body.as_bytes()) {
            Failed::Final(WrapError::Damaged(_)) => Reads::Damaged,
            Failed::Retry(WrapError::Unavailable(_)) => Reads::OutageTriedAgain,
            Failed::Final(WrapError::Unavailable(_)) => Reads::OutageFinal,
            Failed::Final(WrapError::Refused(_)) => Reads::Refused,
            Failed::Retry(_) | Failed::Final(_) => panic!("{kind} reads as nothing known"),
        }
    }

    #[test]
    fn spec_dsec_006_every_key_service_answer_reads_as_one_kind() {
        for (status, kind, expected) in [
            (400, "InvalidCiphertextException", Reads::Damaged),
            (400, "IncorrectKeyException", Reads::Damaged),
            (400, "ThrottlingException", Reads::OutageTriedAgain),
            (500, "KMSInternalException", Reads::OutageTriedAgain),
            (503, "DependencyTimeoutException", Reads::OutageTriedAgain),
            (500, "KeyUnavailableException", Reads::OutageTriedAgain),
            (503, "ServiceUnavailableException", Reads::OutageTriedAgain),
            (500, "InternalFailure", Reads::OutageTriedAgain),
            (400, "ExpiredTokenException", Reads::OutageFinal),
            (400, "RequestExpired", Reads::OutageFinal),
            (400, "AccessDeniedException", Reads::Refused),
            (400, "KMSInvalidStateException", Reads::Refused),
            (400, "DisabledException", Reads::Refused),
            (400, "NotFoundException", Reads::Refused),
            (400, "InvalidKeyUsageException", Reads::Refused),
            (400, "InvalidGrantTokenException", Reads::Refused),
            (400, "InvalidSignatureException", Reads::Refused),
            (400, "ValidationException", Reads::Refused),
        ] {
            assert_eq!(reads(status, kind), expected, "{kind}");
        }
        for (status, expected) in [
            (408, Reads::OutageTriedAgain),
            (429, Reads::OutageTriedAgain),
            (502, Reads::OutageTriedAgain),
            (403, Reads::Refused),
        ] {
            assert!(
                matches!(
                    (failure(status, b"not json"), &expected),
                    (
                        Failed::Retry(WrapError::Unavailable(_)),
                        Reads::OutageTriedAgain
                    ) | (Failed::Final(WrapError::Refused(_)), Reads::Refused)
                ),
                "status {status}"
            );
        }
    }
}
