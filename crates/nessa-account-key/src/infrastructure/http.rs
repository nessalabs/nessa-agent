use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use nessa_cloud_contract::{
    AccountKey, AccountPublicKey, AnswerApprovalRequest, Approval, ApprovalPage, ArtifactKey,
    AskForApprovalRequest, ChangeArtifactKeyRequest, CloseApprovalRequest, KeyRef,
    LockForServersRequest, MakeArtifactKeyRequest, OwnedKeyPage, Refusal, Refused,
    RemoveArtifactKeyRequest, SaveAccountKeyRequest, ServerLock, ShowApprovalRequest,
};
use nessa_telemetry::{send_to, ServiceAnswer};
use reqwest::{Method, StatusCode};
use serde::{de::DeserializeOwned, Serialize};
use url::Url;
use zeroize::Zeroizing;

use crate::application::{KeyDirectory, KeyServices, Session, SignedIn};
use crate::domain::KeyServiceProblem;

const SERVICE: &str = "nessa-pages";
const MOST_RESPONSE_BYTES: usize = 2 * 1024 * 1024;
const MOST_APPROVAL_PAGES: usize = 10;

pub struct ServiceAccess {
    pub base: Url,
    pub token: Zeroizing<String>,
}

pub trait ServiceAccesses: Send + Sync {
    fn access(&self, session: &Session) -> Option<ServiceAccess>;
}

pub struct SignedInAccess {
    pub base: Url,
    pub signed_in: Arc<SignedIn>,
}

impl ServiceAccesses for SignedInAccess {
    fn access(&self, session: &Session) -> Option<ServiceAccess> {
        let sign_in = self.signed_in.sign_in()?;
        (sign_in.session == *session).then(|| ServiceAccess {
            base: self.base.clone(),
            token: sign_in.token,
        })
    }
}

pub struct HttpKeyServices {
    http: reqwest::Client,
    accesses: Arc<dyn ServiceAccesses>,
}

struct HttpKeyDirectory {
    http: reqwest::Client,
    accesses: Arc<dyn ServiceAccesses>,
    session: Session,
}

impl KeyServices for HttpKeyServices {
    fn of(&self, session: &Session) -> Arc<dyn KeyDirectory> {
        Arc::new(HttpKeyDirectory {
            http: self.http.clone(),
            accesses: self.accesses.clone(),
            session: session.clone(),
        })
    }
}

impl HttpKeyServices {
    pub fn new(accesses: Arc<dyn ServiceAccesses>) -> Result<Self, KeyServiceProblem> {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let http = reqwest::Client::builder()
            .user_agent("Nessa-Account-Key")
            .timeout(Duration::from_secs(15))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|_| KeyServiceProblem::Unavailable)?;
        Ok(Self { http, accesses })
    }
}

impl HttpKeyDirectory {
    async fn send<Body: Serialize + Sync>(
        &self,
        method: Method,
        path: &[&str],
        query: &[(&str, String)],
        body: Option<&Body>,
    ) -> Result<Zeroizing<Vec<u8>>, KeyServiceProblem> {
        let access = self
            .accesses
            .access(&self.session)
            .ok_or(KeyServiceProblem::SignInRequired)?;
        let mut url = access.base;
        url.path_segments_mut()
            .map_err(|()| KeyServiceProblem::Refused)?
            .pop_if_empty()
            .extend(["_api", "v1", "keys"]);
        for segment in path {
            if segment.is_empty() || segment.bytes().all(|byte| byte == b'.') {
                return Err(KeyServiceProblem::Refused);
            }
            url.path_segments_mut()
                .map_err(|()| KeyServiceProblem::Refused)?
                .push(segment);
        }
        for (name, value) in query {
            url.query_pairs_mut().append_pair(name, value);
        }
        let mut request = self
            .http
            .request(method, url)
            .bearer_auth(access.token.as_str());
        if let Some(body) = body {
            let bytes = serde_json::to_vec(body).map_err(|_| KeyServiceProblem::Refused)?;
            request = request
                .header("content-type", "application/json")
                .body(bytes);
        }
        let response = send_to(SERVICE, request)
            .await
            .map_err(|_| KeyServiceProblem::Unavailable)?;
        let status = response.status();
        let bytes = bounded(response).await?;
        if status.is_success() {
            return Ok(bytes);
        }
        Err(refusal(status, &bytes))
    }

    async fn get<Answer: DeserializeOwned>(
        &self,
        path: &[&str],
        query: &[(&str, String)],
    ) -> Result<Answer, KeyServiceProblem> {
        read(&self.send::<()>(Method::GET, path, query, None).await?)
    }

    async fn find<Answer: DeserializeOwned>(
        &self,
        path: &[&str],
        query: &[(&str, String)],
    ) -> Result<Option<Answer>, KeyServiceProblem> {
        match self.get(path, query).await {
            Ok(found) => Ok(Some(found)),
            Err(KeyServiceProblem::NotFound) => Ok(None),
            Err(problem) => Err(problem),
        }
    }

    async fn post<Body: Serialize + Sync, Answer: DeserializeOwned>(
        &self,
        path: &[&str],
        body: &Body,
    ) -> Result<Answer, KeyServiceProblem> {
        read(&self.send(Method::POST, path, &[], Some(body)).await?)
    }
}

fn read<Answer: DeserializeOwned>(bytes: &[u8]) -> Result<Answer, KeyServiceProblem> {
    serde_json::from_slice(bytes).map_err(|_| KeyServiceProblem::Malformed)
}

async fn bounded(mut response: ServiceAnswer) -> Result<Zeroizing<Vec<u8>>, KeyServiceProblem> {
    let mut bytes = Zeroizing::new(Vec::new());
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| KeyServiceProblem::Unavailable)?
    {
        if chunk.len() > MOST_RESPONSE_BYTES - bytes.len() {
            return Err(KeyServiceProblem::Malformed);
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

fn refusal(status: StatusCode, bytes: &[u8]) -> KeyServiceProblem {
    let Ok(Refused { error }) = serde_json::from_slice::<Refused>(bytes) else {
        return if status.is_server_error() {
            KeyServiceProblem::Unavailable
        } else {
            KeyServiceProblem::Malformed
        };
    };
    match error {
        Refusal::AccountKeyReplaced { newest, .. } => {
            KeyServiceProblem::AccountKeyReplaced { newest }
        }
        Refusal::Changed { current, .. } => KeyServiceProblem::Changed { current },
        Refusal::Forbidden { .. } => KeyServiceProblem::Forbidden,
        Refusal::KeyInUse { .. } => KeyServiceProblem::KeyInUse,
        Refusal::NotFound { .. } => KeyServiceProblem::NotFound,
        Refusal::ProofRefused { .. } => KeyServiceProblem::ProofRefused,
        Refusal::RequestReused { .. } => KeyServiceProblem::RequestReused,
        Refusal::SignInRequired { .. } => KeyServiceProblem::SignInRequired,
        Refusal::SlowDown {
            retry_after_seconds,
            ..
        } => KeyServiceProblem::SlowDown {
            seconds: retry_after_seconds,
        },
        Refusal::TemporarilyUnavailable { .. } => KeyServiceProblem::Unavailable,
        _ if status.is_server_error() => KeyServiceProblem::Unavailable,
        _ => KeyServiceProblem::Refused,
    }
}

fn version_query(version: Option<u32>) -> Vec<(&'static str, String)> {
    version
        .map(|version| ("version", version.to_string()))
        .into_iter()
        .collect()
}

fn page_query(after: Option<&str>) -> Vec<(&'static str, String)> {
    after
        .map(|after| ("after", after.to_owned()))
        .into_iter()
        .collect()
}

#[async_trait]
impl KeyDirectory for HttpKeyDirectory {
    async fn account_key(&self) -> Result<Option<AccountKey>, KeyServiceProblem> {
        self.find(&["account"], &[]).await
    }

    async fn approved_account_key(&self) -> Result<Option<AccountKey>, KeyServiceProblem> {
        self.find(&["account", "approved"], &[]).await
    }

    async fn save_account_key(
        &self,
        request: &SaveAccountKeyRequest,
    ) -> Result<AccountKey, KeyServiceProblem> {
        self.post(&["account"], request).await
    }

    async fn account_public_key(
        &self,
        account: &str,
        version: Option<u32>,
    ) -> Result<Option<AccountPublicKey>, KeyServiceProblem> {
        self.find(&["people", account], &version_query(version))
            .await
    }

    async fn approvals(&self) -> Result<Vec<Approval>, KeyServiceProblem> {
        let mut found = Vec::new();
        let mut after: Option<String> = None;
        for _ in 0..MOST_APPROVAL_PAGES {
            let page: ApprovalPage = self
                .get(&["approvals"], &page_query(after.as_deref()))
                .await?;
            found.extend(page.items);
            if page.next.is_none() {
                return Ok(found);
            }
            after = page.next;
        }
        Err(KeyServiceProblem::Malformed)
    }

    async fn approval(&self, approval: &str) -> Result<Option<Approval>, KeyServiceProblem> {
        self.find(&["approvals", approval], &[]).await
    }

    async fn ask_for_approval(
        &self,
        request: &AskForApprovalRequest,
    ) -> Result<Approval, KeyServiceProblem> {
        self.post(&["approvals"], request).await
    }

    async fn answer_approval(
        &self,
        approval: &str,
        request: &AnswerApprovalRequest,
    ) -> Result<Approval, KeyServiceProblem> {
        self.post(&["approvals", approval, "answer"], request).await
    }

    async fn show_approval(
        &self,
        approval: &str,
        request: &ShowApprovalRequest,
    ) -> Result<Approval, KeyServiceProblem> {
        self.post(&["approvals", approval, "show"], request).await
    }

    async fn close_approval(
        &self,
        approval: &str,
        request: &CloseApprovalRequest,
    ) -> Result<(), KeyServiceProblem> {
        self.send(
            Method::POST,
            &["approvals", approval, "close"],
            &[],
            Some(request),
        )
        .await
        .map(|_| ())
    }

    async fn artifact_keys(&self, after: Option<&str>) -> Result<OwnedKeyPage, KeyServiceProblem> {
        self.get(&["artifacts"], &page_query(after)).await
    }

    async fn artifact_key(
        &self,
        key: &str,
        version: Option<u32>,
    ) -> Result<Option<ArtifactKey>, KeyServiceProblem> {
        self.find(&["artifacts", key], &version_query(version))
            .await
    }

    async fn make_artifact_key(
        &self,
        request: &MakeArtifactKeyRequest,
    ) -> Result<ArtifactKey, KeyServiceProblem> {
        self.post(&["artifacts"], request).await
    }

    async fn change_artifact_key(
        &self,
        key: &KeyRef,
        request: &ChangeArtifactKeyRequest,
    ) -> Result<ArtifactKey, KeyServiceProblem> {
        self.post(&["artifacts", &key.key, &key.version.to_string()], request)
            .await
    }

    async fn remove_artifact_key(
        &self,
        key: &KeyRef,
        request: &RemoveArtifactKeyRequest,
    ) -> Result<(), KeyServiceProblem> {
        self.send(
            Method::POST,
            &["artifacts", &key.key, &key.version.to_string(), "remove"],
            &[],
            Some(request),
        )
        .await
        .map(|_| ())
    }

    async fn lock_for_servers(
        &self,
        request: &LockForServersRequest,
    ) -> Result<ServerLock, KeyServiceProblem> {
        self.post(&["server-locks"], request).await
    }
}
