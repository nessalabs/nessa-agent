use std::sync::Arc;

use super::socket::{failure, failure_with_details, success};
use super::state::ProductRouteState;
use crate::conversation::application::model_accounts::{
    ModelAccountApplied, ModelAccountChange, ModelAccountStore, ModelAccounts,
};
use crate::product::method_list::ProductMethod;
use nessa_agent_launch::spec::EgressProvider;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_auth::domain::{GroupId, GroupStatus, OrganizationId};
use nessa_contract_machines::shapes::{
    ModelAccountChangeResult, ModelAccountClearKeyParams, ModelAccountParams,
    ModelAccountSetKeyParams, ModelAccountView, ModelProviderName,
};
use nessa_deployment::application::Revision;
use nessa_mcp_authorization::application::team_connectors::TeamStoreError;
use nessa_model_egress::application::{KeyProbe, ModelGateway, ModelKeyWriter, ProviderKey};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use serde::de::DeserializeOwned;
use serde_json::json;
use sha2::{Digest, Sha256};

const MAX_REQUEST_ID_BYTES: usize = 256;
const MAX_KEY_BYTES: usize = 512;
const MAX_WIRE_INTEGER: u64 = 9_007_199_254_740_991;
const UNAVAILABLE: &str = "model_account_store_unavailable";

pub struct ModelAccountRoutes {
    accounts: Arc<dyn ModelAccountStore>,
    keys: Arc<dyn ModelKeyWriter>,
    providers: Vec<Arc<dyn ModelGateway>>,
    changing: tokio::sync::Mutex<()>,
}

impl ModelAccountRoutes {
    pub fn new(
        accounts: Arc<dyn ModelAccountStore>,
        keys: Arc<dyn ModelKeyWriter>,
        providers: Vec<Arc<dyn ModelGateway>>,
    ) -> Self {
        Self {
            accounts,
            keys,
            providers,
            changing: tokio::sync::Mutex::new(()),
        }
    }
}

pub(super) async fn dispatch(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    method: ProductMethod,
    frame: RequestFrame,
) -> OutgoingMessage {
    let Some(routes) = state.accounts.model_accounts.as_deref() else {
        return failure(&frame.id, UNAVAILABLE);
    };
    let caller = Caller {
        organization: session.context().organization_id(),
        principal: session.context().principal_id().as_str(),
        credential: session.context().credential_id(),
    };
    let RequestFrame { id, params, .. } = frame;
    let answer = match method {
        ProductMethod::ModelAccountGet => match read::<ModelAccountParams>(params) {
            Some(params) => get(state, routes, &caller, params).await,
            None => Err(Refusal::Code("invalid_request")),
        },
        ProductMethod::ModelAccountSetKey => match read::<ModelAccountSetKeyParams>(params) {
            Some(params) => set_key(state, routes, &caller, params).await,
            None => Err(Refusal::Code("invalid_request")),
        },
        ProductMethod::ModelAccountClearKey => match read::<ModelAccountClearKeyParams>(params) {
            Some(params) => clear_key(state, routes, &caller, params).await,
            None => Err(Refusal::Code("invalid_request")),
        },
        _ => Err(Refusal::Code("invalid_request")),
    };
    match answer {
        Ok(Answer::View(view)) => success(&id, &view),
        Ok(Answer::Changed(result)) => success(&id, &result),
        Err(Refusal::Stale(revision)) => failure_with_details(
            &id,
            "revision_conflict",
            json!({ "revision": revision.get() }),
        ),
        Err(Refusal::Code(code)) => {
            if code != "invalid_request" {
                tracing::info!(code, "model account command refused");
            }
            failure(&id, code)
        }
    }
}

struct Caller<'a> {
    organization: &'a OrganizationId,
    principal: &'a str,
    credential: &'a nessa_auth::domain::CredentialId,
}

enum Answer {
    View(ModelAccountView),
    Changed(ModelAccountChangeResult),
}

enum Refusal {
    Stale(Revision),
    Code(&'static str),
}

fn read<T: DeserializeOwned>(params: serde_json::Value) -> Option<T> {
    serde_json::from_value(params).ok()
}

fn store(error: TeamStoreError) -> Refusal {
    tracing::warn!(%error, "model accounts could not be read or saved");
    Refusal::Code(UNAVAILABLE)
}

fn provider_of(name: ModelProviderName) -> EgressProvider {
    match name {
        ModelProviderName::Anthropic => EgressProvider::Anthropic,
        ModelProviderName::Openai => EgressProvider::Openai,
    }
}

fn provider_label(provider: EgressProvider) -> &'static str {
    match provider {
        EgressProvider::Anthropic => "anthropic",
        EgressProvider::Openai => "openai",
    }
}

fn provider_name(provider: EgressProvider) -> ModelProviderName {
    match provider {
        EgressProvider::Anthropic => ModelProviderName::Anthropic,
        EgressProvider::Openai => ModelProviderName::Openai,
    }
}

fn group_id(id: &str) -> Result<GroupId, Refusal> {
    GroupId::new(id.to_owned()).map_err(|_| Refusal::Code("invalid_request"))
}

fn command(request: &str, revision: u64) -> Result<Revision, Refusal> {
    if request.is_empty() || request.len() > MAX_REQUEST_ID_BYTES || revision > MAX_WIRE_INTEGER {
        return Err(Refusal::Code("invalid_request"));
    }
    Ok(Revision::new(revision))
}

fn kept_request(caller: &Caller<'_>, request: &str) -> String {
    format!("{}\u{1f}{request}", caller.principal)
}

fn key_fingerprint(
    caller: &Caller<'_>,
    group: &GroupId,
    provider: EgressProvider,
    key: &str,
) -> String {
    let digest = Sha256::new()
        .chain_update(b"nessa-model-key\0")
        .chain_update(caller.organization.as_str().as_bytes())
        .chain_update([0])
        .chain_update(group.as_str().as_bytes())
        .chain_update([0])
        .chain_update(provider_label(provider).as_bytes())
        .chain_update([0])
        .chain_update(key.as_bytes())
        .finalize();
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

struct Groups {
    root: GroupId,
}

async fn live_group(
    state: &ProductRouteState,
    caller: &Caller<'_>,
    group: &GroupId,
) -> Result<Groups, Refusal> {
    let registry = state
        .accounts
        .groups
        .as_ref()
        .ok_or(Refusal::Code(UNAVAILABLE))?;
    let view = registry
        .groups(caller.organization)
        .await
        .map_err(|_| Refusal::Code(UNAVAILABLE))?;
    let root = view
        .groups
        .iter()
        .find(|listed| listed.parent.is_none())
        .map(|listed| listed.id.clone())
        .ok_or(Refusal::Code(UNAVAILABLE))?;
    let live = view
        .groups
        .iter()
        .any(|listed| &listed.id == group && listed.status == GroupStatus::Active);
    if !live {
        return Err(Refusal::Code("group_not_found"));
    }
    Ok(Groups { root })
}

fn view(accounts: &ModelAccounts, group: &GroupId, root: &GroupId) -> ModelAccountView {
    ModelAccountView {
        group_id: group.as_str().to_owned(),
        revision: accounts.revision.get(),
        keys: accounts
            .keys(group)
            .into_iter()
            .map(provider_name)
            .collect(),
        falls_back_to_organization: accounts.falls_back(group, root),
    }
}

async fn get(
    state: &ProductRouteState,
    routes: &ModelAccountRoutes,
    caller: &Caller<'_>,
    params: ModelAccountParams,
) -> Result<Answer, Refusal> {
    let group = group_id(&params.group_id)?;
    let groups = live_group(state, caller, &group).await?;
    let accounts = routes
        .accounts
        .read(caller.organization)
        .await
        .map_err(store)?;
    Ok(Answer::View(view(&accounts, &group, &groups.root)))
}

fn changed(request: String, applied: ModelAccountApplied) -> Result<Answer, Refusal> {
    let (applied, revision) = match applied {
        ModelAccountApplied::Committed(revision) => (true, revision),
        ModelAccountApplied::Repeated(revision) => (false, revision),
        ModelAccountApplied::Stale(revision) => return Err(Refusal::Stale(revision)),
        ModelAccountApplied::Reused => return Err(Refusal::Code("invalid_request")),
    };
    Ok(Answer::Changed(ModelAccountChangeResult {
        request_id: request,
        applied,
        revision: revision.get(),
    }))
}

struct Command<'a> {
    caller: &'a Caller<'a>,
    request: String,
    kept: String,
    expected: Revision,
    change: ModelAccountChange,
    fingerprint: String,
}

impl Command<'_> {
    async fn replayed(&self, routes: &ModelAccountRoutes) -> Result<Option<Answer>, Refusal> {
        match routes
            .accounts
            .replayed(
                self.caller.organization,
                &self.kept,
                &self.change,
                &self.fingerprint,
            )
            .await
            .map_err(store)?
        {
            Some(applied) => changed(self.request.clone(), applied).map(Some),
            None => Ok(None),
        }
    }

    async fn run(
        self,
        state: &ProductRouteState,
        routes: &ModelAccountRoutes,
        key: Option<&ProviderKey>,
    ) -> Result<Answer, Refusal> {
        let _changing = routes.changing.lock().await;
        if let Some(answer) = self.replayed(routes).await? {
            return Ok(answer);
        }
        let _admitted = if key.is_some() {
            let held = state
                .admission_hold(self.caller.credential)
                .await
                .map_err(|_| Refusal::Code(UNAVAILABLE))?;
            live_group(state, self.caller, self.change.group()).await?;
            held
        } else {
            None
        };
        let current = routes
            .accounts
            .read(self.caller.organization)
            .await
            .map_err(store)?;
        if current.revision != self.expected {
            return Err(Refusal::Stale(current.revision));
        }
        let organization = self.caller.organization.as_str();
        let group = self.change.group().as_str();
        let provider = self.change.provider();
        let written = match key {
            Some(key) => routes.keys.set(organization, group, provider, key).await,
            None => routes.keys.clear(organization, group, provider).await,
        };
        let previous = match written {
            Ok(previous) => previous,
            Err(error) => {
                tracing::warn!(%error, "a model key could not be written");
                return Err(Refusal::Code(UNAVAILABLE));
            }
        };
        let applied = routes
            .accounts
            .apply(
                self.caller.organization,
                self.expected,
                &self.kept,
                self.change.clone(),
                &self.fingerprint,
            )
            .await;
        let recorded = match &applied {
            Ok(ModelAccountApplied::Committed(_)) => true,
            Ok(_) => false,
            Err(_) => matches!(
                routes
                    .accounts
                    .replayed(
                        self.caller.organization,
                        &self.kept,
                        &self.change,
                        &self.fingerprint,
                    )
                    .await,
                Ok(Some(ModelAccountApplied::Repeated(_))) | Err(_)
            ),
        };
        if !recorded {
            let restored = match &previous {
                Some(previous) => {
                    routes
                        .keys
                        .set(organization, group, provider, previous)
                        .await
                }
                None => routes.keys.clear(organization, group, provider).await,
            };
            if let Err(error) = restored {
                tracing::error!(%error, "a model key change failed and its key could not be put back");
            }
        }
        changed(self.request, applied.map_err(store)?)
    }
}

fn key_fits(key: &str) -> bool {
    !key.is_empty() && key.len() <= MAX_KEY_BYTES && key.bytes().all(|byte| byte.is_ascii_graphic())
}

async fn set_key(
    state: &ProductRouteState,
    routes: &ModelAccountRoutes,
    caller: &Caller<'_>,
    params: ModelAccountSetKeyParams,
) -> Result<Answer, Refusal> {
    let expected = command(&params.request_id, params.revision)?;
    let group = group_id(&params.group_id)?;
    if !key_fits(&params.api_key) {
        return Err(Refusal::Code("invalid_request"));
    }
    let provider = provider_of(params.provider);
    let fingerprint = key_fingerprint(caller, &group, provider, &params.api_key);
    let key = ProviderKey::new(params.api_key);
    let command = Command {
        caller,
        kept: kept_request(caller, &params.request_id),
        request: params.request_id,
        expected,
        change: ModelAccountChange::KeySet { group, provider },
        fingerprint,
    };
    if let Some(answer) = command.replayed(routes).await? {
        return Ok(answer);
    }
    live_group(state, caller, command.change.group()).await?;
    let gateway = routes
        .providers
        .iter()
        .find(|gateway| gateway.provider() == provider)
        .ok_or(Refusal::Code(UNAVAILABLE))?;
    match gateway.probe(&key).await {
        KeyProbe::Accepted => {}
        KeyProbe::Rejected => return Err(Refusal::Code("model_key_rejected")),
        KeyProbe::Unanswered => return Err(Refusal::Code("model_provider_unanswered")),
    }
    command.run(state, routes, Some(&key)).await
}

async fn clear_key(
    state: &ProductRouteState,
    routes: &ModelAccountRoutes,
    caller: &Caller<'_>,
    params: ModelAccountClearKeyParams,
) -> Result<Answer, Refusal> {
    let expected = command(&params.request_id, params.revision)?;
    let group = group_id(&params.group_id)?;
    let provider = provider_of(params.provider);
    let command = Command {
        caller,
        kept: kept_request(caller, &params.request_id),
        request: params.request_id,
        expected,
        change: ModelAccountChange::KeyCleared { group, provider },
        fingerprint: String::new(),
    };
    if let Some(answer) = command.replayed(routes).await? {
        return Ok(answer);
    }
    command.run(state, routes, None).await
}

#[cfg(test)]
#[path = "../../tests/product/model_accounts.rs"]
mod tests;
