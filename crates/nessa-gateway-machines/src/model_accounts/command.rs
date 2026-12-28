use nessa_agent_launch::spec::EgressProvider;
use nessa_auth_ports::domain::GroupId;
use nessa_contract_machines::shapes::ModelAccountChangeResult;
use nessa_conversation::application::model_accounts::{ModelAccountApplied, ModelAccountChange};
use nessa_deployment::application::Revision;
use nessa_gateway_frame::Caller;
use nessa_mcp_authorization::application::team_connectors::TeamStoreError;
use nessa_model_egress::application::ProviderKey;
use sha2::{Digest, Sha256};

use super::refusals::{unread, NotChanged, NotRead};
use super::{ModelAccountsArea, ModelKeys};

pub(super) fn kept_request(caller: &Caller, request: &str) -> String {
    format!("{}\u{1f}{request}", caller.principal().as_str())
}

fn provider_label(provider: EgressProvider) -> &'static str {
    match provider {
        EgressProvider::Anthropic => "anthropic",
        EgressProvider::Openai => "openai",
    }
}

pub(super) fn key_fingerprint(
    caller: &Caller,
    group: &GroupId,
    provider: EgressProvider,
    key: &str,
) -> String {
    let digest = Sha256::new()
        .chain_update(b"nessa-model-key\0")
        .chain_update(caller.organization().as_str().as_bytes())
        .chain_update([0])
        .chain_update(group.as_str().as_bytes())
        .chain_update([0])
        .chain_update(provider_label(provider).as_bytes())
        .chain_update([0])
        .chain_update(key.as_bytes())
        .finalize();
    hex::encode(digest)
}

pub(super) struct Command<'a> {
    pub area: &'a ModelAccountsArea,
    pub kept: &'a ModelKeys,
    pub caller: &'a Caller,
    pub request: String,
    pub named: String,
    pub expected: Revision,
    pub change: ModelAccountChange,
    pub fingerprint: String,
}

impl Command<'_> {
    async fn recorded(&self) -> Result<Option<ModelAccountApplied>, TeamStoreError> {
        let organization = self.caller.organization();
        let accounts = &self.kept.accounts;
        accounts
            .replayed(organization, &self.named, &self.change, &self.fingerprint)
            .await
    }

    pub(super) async fn repeated(&self) -> Result<Option<ModelAccountChangeResult>, NotChanged> {
        let recorded = self.recorded().await.map_err(|error| {
            tracing::warn!(%error, "a model account request could not be looked up");
            NotChanged::Unsaved
        })?;
        recorded.map(|applied| self.changed(applied)).transpose()
    }

    fn changed(
        &self,
        applied: ModelAccountApplied,
    ) -> Result<ModelAccountChangeResult, NotChanged> {
        let (applied, revision) = match applied {
            ModelAccountApplied::Committed(revision) => (true, revision),
            ModelAccountApplied::Repeated(revision) => (false, revision),
            ModelAccountApplied::Stale(revision) => return Err(NotChanged::Stale(revision)),
            ModelAccountApplied::Reused => return Err(NotChanged::Reused),
        };
        Ok(ModelAccountChangeResult {
            request_id: self.request.clone(),
            applied,
            revision: revision.get(),
        })
    }

    async fn put(&self, key: Option<&ProviderKey>) -> Result<Option<ProviderKey>, NotChanged> {
        let organization = self.caller.organization().as_str();
        let group = self.change.group().as_str();
        let provider = self.change.provider();
        let written = match key {
            Some(key) => self.kept.keys.set(organization, group, provider, key).await,
            None => self.kept.keys.clear(organization, group, provider).await,
        };
        written.map_err(|error| {
            tracing::warn!(%error, "a model key could not be written");
            NotChanged::Unsaved
        })
    }

    async fn put_back(&self, previous: Option<&ProviderKey>) -> Result<(), NotChanged> {
        self.put(previous).await.map(|_| ()).inspect_err(|_| {
            tracing::error!("a model key change failed and its key could not be put back");
        })
    }

    pub(super) async fn run(
        self,
        key: Option<&ProviderKey>,
    ) -> Result<ModelAccountChangeResult, NotChanged> {
        let _changing = self.area.changing.lock().await;
        if let Some(answer) = self.repeated().await? {
            return Ok(answer);
        }
        let mut _admitted = None;
        if key.is_some() {
            if let Some(admission) = &self.area.admission {
                let held = admission.hold(self.caller.credential()).await;
                _admitted = Some(held.map_err(|_| NotRead::Unavailable)?);
            }
            let group = self.change.group();
            self.area.root_above(self.caller, group).await?;
        }
        let organization = self.caller.organization();
        let current = self.kept.accounts.read(organization).await;
        let current = current.map_err(unread)?.revision;
        if current != self.expected {
            return Err(NotChanged::Stale(current));
        }
        let previous = self.put(key).await?;
        let applied = self
            .kept
            .accounts
            .apply(
                organization,
                self.expected,
                &self.named,
                self.change.clone(),
                &self.fingerprint,
            )
            .await;
        let stands = match &applied {
            Ok(ModelAccountApplied::Committed(_)) => true,
            Ok(_) => false,
            Err(_) => matches!(
                self.recorded().await,
                Ok(Some(ModelAccountApplied::Repeated(_))) | Err(_)
            ),
        };
        if !stands {
            self.put_back(previous.as_ref()).await?;
        }
        let applied = applied.map_err(|error| {
            tracing::warn!(%error, "a model account change could not be saved");
            NotChanged::Unsaved
        })?;
        self.changed(applied)
    }
}
