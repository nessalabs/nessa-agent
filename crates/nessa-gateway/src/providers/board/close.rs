use super::{validator, CallError, Job, Probe, Session, Unavailable};
use nessa_contract_work::shapes::{
    IssueProvidersCloseIssueParams, ProviderCloseOutcome as Outcome,
};
use nessa_issues::application::provider::{Checkpoint, ContentKind};
use serde_json::json;
use sha2::{Digest, Sha256};
use tokio::io::{AsyncRead, AsyncWrite};

pub(crate) struct Intent {
    handle: String,
    version: String,
    token: String,
}

pub(super) fn token(probe: &Probe, handle: &str, version: &str) -> Result<String, Unavailable> {
    let registration = probe.binding.as_ref().ok_or(Unavailable)?.registration;
    let key = json!(["close-v1", registration.to_string(), handle, version]);
    Ok(hex::encode(Sha256::digest(key.to_string())))
}

impl Job {
    pub(crate) fn close(
        probe: &Probe,
        before: &Checkpoint,
        params: &IssueProvidersCloseIssueParams,
    ) -> Result<Self, Unavailable> {
        let (handle, descriptor) = before
            .descriptors
            .iter()
            .find(|(_, d)| d.id == params.issue_id && d.kind == ContentKind::Issue)
            .ok_or(Unavailable)?;
        let version = &descriptor.active.as_ref().ok_or(Unavailable)?.version;
        let token = token(probe, handle, version)?;
        if token != params.close_token {
            return Err(Unavailable);
        }
        Ok(Self::Close(Intent {
            handle: handle.clone(),
            version: version.clone(),
            token,
        }))
    }
}

impl<W: AsyncWrite + Unpin, R: AsyncRead + Unpin> Session<'_, '_, W, R> {
    pub(super) async fn close(&mut self, intent: &Intent) -> Result<Outcome, CallError> {
        let host = self.probe.host.clone();
        let operation = intent.token.clone();
        let pending = nessa_telemetry::blocking(move || host.pending(&operation))
            .await
            .map_err(|_| Unavailable)??;
        if pending {
            let receipt = self
                .call("receipt", json!({"operation":intent.token}))
                .await?;
            return Ok(match receipt["kind"].as_str() {
                Some("applied") => Outcome::Applied,
                Some("unapplied") => Outcome::Unapplied,
                _ => Outcome::Unknown,
            });
        }
        let key = json!({"handle":intent.handle,"version":intent.version});
        let mut issue = self.content(key.clone(), &mut 0, &mut Vec::new()).await?;
        if !validator("#/$defs/issue")
            .ok_or(Unavailable)?
            .is_valid(&issue)
        {
            return Err(CallError::Unavailable);
        }
        let mut workflow = issue["workflow"].take();
        workflow["state"] = json!("done");
        let change = json!({"operation":intent.token,"handle":intent.handle,"expectedVersion":intent.version,"edit":{"kind":"workflow","workflow":workflow}});
        self.call("visible", key).await?;
        self.call("mutate", change).await?;
        Ok(Outcome::Applied)
    }
}
