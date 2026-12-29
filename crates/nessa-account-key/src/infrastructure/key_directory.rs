use std::sync::Arc;

use async_trait::async_trait;
use nessa_cloud_client::{CallError, CallProblem, CloudRequest, SignedInClient, Target};
use nessa_cloud_contract::{
    AccountKey, AccountKeyOpenings, AccountPublicKey, AnswerApprovalRequest, Approval,
    ApprovalPage, ArtifactKey, AskForApprovalRequest, ChangeArtifactKeyRequest,
    CloseApprovalRequest, KeyRef, LockForServersRequest, MakeArtifactKeyRequest, NessaKey,
    OpenAccountKeyRequest, OpenedAccountKey, OwnedKeyPage, Refusal, RemoveArtifactKeyRequest,
    SaveAccountKeyRequest, ServerLock, ShowApprovalRequest,
};
use serde::{de::DeserializeOwned, Serialize};
use zeroize::Zeroizing;

use super::cloud::CloudCalls;
use crate::application::{Holding, KeyDirectory, KeyServices};
use crate::domain::KeyServiceProblem;

const MOST_RESPONSE_BYTES: usize = 2 * 1024 * 1024;
const MOST_APPROVAL_PAGES: usize = 10;

struct CloudKeyDirectory {
    cloud: SignedInClient,
}

impl KeyServices for CloudCalls {
    fn of(&self, holding: &Arc<Holding>) -> Arc<dyn KeyDirectory> {
        Arc::new(CloudKeyDirectory {
            cloud: Self::of(self, holding),
        })
    }
}

fn target(path: &[&str], query: &[(&str, String)]) -> Result<Target, KeyServiceProblem> {
    let path = [&["keys"], path].concat();
    let query: Vec<_> = query
        .iter()
        .map(|(name, value)| (*name, value.as_str()))
        .collect();
    Target::with_query(&path, &query).map_err(|_| KeyServiceProblem::Refused)
}

impl CloudKeyDirectory {
    async fn answer(&self, request: CloudRequest) -> Result<Zeroizing<Vec<u8>>, KeyServiceProblem> {
        let request = request.answered_by_at_most(MOST_RESPONSE_BYTES);
        let answered = self.cloud.send(&request).await;
        answered.map(Zeroizing::new).map_err(problem)
    }

    async fn sends<Body: Serialize + Sync>(
        &self,
        path: &[&str],
        body: &Body,
    ) -> Result<Zeroizing<Vec<u8>>, KeyServiceProblem> {
        let request = CloudRequest::post(target(path, &[])?, body);
        self.answer(request.map_err(|_| KeyServiceProblem::Refused)?)
            .await
    }

    async fn get<Answer: DeserializeOwned>(
        &self,
        path: &[&str],
        query: &[(&str, String)],
    ) -> Result<Answer, KeyServiceProblem> {
        read(&self.answer(CloudRequest::get(target(path, query)?)).await?)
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
        read(&self.sends(path, body).await?)
    }
}

fn read<Answer: DeserializeOwned>(bytes: &[u8]) -> Result<Answer, KeyServiceProblem> {
    serde_json::from_slice(bytes).map_err(|_| KeyServiceProblem::Malformed)
}

fn problem(error: CallError) -> KeyServiceProblem {
    match error.into_problem() {
        CallProblem::Refused(refusal) => refused(*refusal),
        CallProblem::SignInRequired | CallProblem::SignInEnded => KeyServiceProblem::SignInRequired,
        CallProblem::SlowDown { retry_after } => KeyServiceProblem::SlowDown {
            seconds: u32::try_from(retry_after.as_secs()).unwrap_or(u32::MAX),
        },
        CallProblem::AnswerTooLarge | CallProblem::AnswerNotUnderstood => {
            KeyServiceProblem::Malformed
        }
        CallProblem::RefusedWithUnknownCode(_) | CallProblem::CannotBeSent => {
            KeyServiceProblem::Refused
        }
        _ => KeyServiceProblem::Unavailable,
    }
}

fn refused(refusal: Refusal) -> KeyServiceProblem {
    match refusal {
        Refusal::AccountKeyReplaced { newest, .. } => {
            KeyServiceProblem::AccountKeyReplaced { newest }
        }
        Refusal::Changed { current, .. } => KeyServiceProblem::Changed { current },
        Refusal::Forbidden { .. } => KeyServiceProblem::Forbidden,
        Refusal::KeyInUse { .. } => KeyServiceProblem::KeyInUse,
        Refusal::NotFound { .. } => KeyServiceProblem::NotFound,
        Refusal::ProofRefused { .. } => KeyServiceProblem::ProofRefused,
        Refusal::RequestReused { .. } => KeyServiceProblem::RequestReused,
        _ => KeyServiceProblem::Refused,
    }
}

fn version_query(version: Option<u32>) -> Vec<(&'static str, String)> {
    let version = version.map(|version| ("version", version.to_string()));
    version.into_iter().collect()
}

fn page_query(after: Option<&str>) -> Vec<(&'static str, String)> {
    let after = after.map(|after| ("after", after.to_owned()));
    after.into_iter().collect()
}

#[async_trait]
impl KeyDirectory for CloudKeyDirectory {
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

    async fn nessa_key(&self) -> Result<Option<NessaKey>, KeyServiceProblem> {
        self.find(&["nessa"], &[]).await
    }

    async fn open_account_key(
        &self,
        request: &OpenAccountKeyRequest,
    ) -> Result<OpenedAccountKey, KeyServiceProblem> {
        self.post(&["account", "open"], request).await
    }

    async fn account_key_openings(&self) -> Result<AccountKeyOpenings, KeyServiceProblem> {
        self.get(&["account", "openings"], &[]).await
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
        self.sends(&["approvals", approval, "close"], request)
            .await
            .map(drop)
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
        let version = key.version.to_string();
        self.sends(&["artifacts", &key.key, &version, "remove"], request)
            .await
            .map(drop)
    }

    async fn lock_for_servers(
        &self,
        request: &LockForServersRequest,
    ) -> Result<ServerLock, KeyServiceProblem> {
        self.post(&["server-locks"], request).await
    }
}
