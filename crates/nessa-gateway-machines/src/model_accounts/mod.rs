use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth::application::group_admin::GroupAdmin;
use nessa_auth::application::ports::AccessAdmission;
use nessa_auth::domain::{GroupId, GroupStatus};
use nessa_contract_machines::methods::{
    ModelAccountClearKey, ModelAccountClearKeyError, ModelAccountGet, ModelAccountGetError,
    ModelAccountSetKey, ModelAccountSetKeyError,
};
use nessa_contract_machines::shapes::{
    ModelAccountChangeResult, ModelAccountClearKeyParams, ModelAccountParams,
    ModelAccountSetKeyParams, ModelAccountView,
};
use nessa_conversation::application::model_accounts::{ModelAccountChange, ModelAccountStore};
use nessa_deployment::application::Revision;
use nessa_gateway_frame::{Caller, Handle, Refused, Routes};
use nessa_model_egress::application::{KeyProbe, ModelGateway, ModelKeyWriter, ProviderKey};
use nessa_product_values::SharedRefusal;

mod command;
mod refusals;
mod told;

use command::{kept_request, key_fingerprint, Command};
use refusals::{unread, NotRead};

const MAX_REQUEST_ID_BYTES: usize = 256;
const MAX_KEY_BYTES: usize = 512;
const MAX_WIRE_INTEGER: u64 = 9_007_199_254_740_991;

pub struct ModelKeys {
    pub accounts: Arc<dyn ModelAccountStore>,
    pub keys: Arc<dyn ModelKeyWriter>,
    pub providers: Vec<Arc<dyn ModelGateway>>,
}

pub struct ModelAccountsArea {
    kept: Option<ModelKeys>,
    groups: Option<Arc<dyn GroupAdmin>>,
    admission: Option<Arc<dyn AccessAdmission>>,
    changing: tokio::sync::Mutex<()>,
}

impl ModelAccountsArea {
    pub fn new(
        kept: Option<ModelKeys>,
        groups: Option<Arc<dyn GroupAdmin>>,
        admission: Option<Arc<dyn AccessAdmission>>,
    ) -> Self {
        Self {
            kept,
            groups,
            admission,
            changing: tokio::sync::Mutex::new(()),
        }
    }

    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<ModelAccountGet, _>(&area)
            .on::<ModelAccountSetKey, _>(&area)
            .on::<ModelAccountClearKey, _>(&area)
    }

    fn kept(&self) -> Result<&ModelKeys, NotRead> {
        self.kept.as_ref().ok_or(NotRead::Unavailable)
    }

    async fn root_above(&self, caller: &Caller, group: &GroupId) -> Result<GroupId, NotRead> {
        let groups = self.groups.as_ref().ok_or(NotRead::Unavailable)?;
        let view = groups.groups(caller.organization()).await;
        let view = view.map_err(|_| NotRead::Unavailable)?;
        let mut listed = view.groups.iter();
        let root = listed
            .find(|listed| listed.parent.is_none())
            .ok_or(NotRead::Unavailable)?;
        let is_live = view
            .groups
            .iter()
            .any(|listed| &listed.id == group && listed.status == GroupStatus::Active);
        if !is_live {
            return Err(NotRead::NoSuchGroup);
        }
        Ok(root.id.clone())
    }
}

fn invalid<E>() -> Refused<E> {
    Refused::Shared(SharedRefusal::InvalidRequest)
}

fn group_named<E>(id: String) -> Result<GroupId, Refused<E>> {
    GroupId::new(id).map_err(|_| invalid())
}

fn at_revision<E>(request: &str, revision: u64) -> Result<Revision, Refused<E>> {
    let fits = (1..=MAX_REQUEST_ID_BYTES).contains(&request.len()) && revision <= MAX_WIRE_INTEGER;
    fits.then(|| Revision::new(revision)).ok_or_else(invalid)
}

fn key_fits(key: &str) -> bool {
    (1..=MAX_KEY_BYTES).contains(&key.len()) && key.bytes().all(|byte| byte.is_ascii_graphic())
}

#[async_trait]
impl Handle<ModelAccountGet> for ModelAccountsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ModelAccountParams,
    ) -> Result<ModelAccountView, Refused<ModelAccountGetError>> {
        let kept = self.kept()?;
        let group = group_named(params.group_id)?;
        let root = self.root_above(caller, &group).await?;
        let accounts = kept.accounts.read(caller.organization()).await;
        Ok(told::view(&accounts.map_err(unread)?, &group, &root))
    }
}

#[async_trait]
impl Handle<ModelAccountSetKey> for ModelAccountsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ModelAccountSetKeyParams,
    ) -> Result<ModelAccountChangeResult, Refused<ModelAccountSetKeyError>> {
        let kept = self.kept()?;
        let expected = at_revision(&params.request_id, params.revision)?;
        let group = group_named(params.group_id)?;
        if !key_fits(&params.api_key) {
            return Err(invalid());
        }
        let provider = told::provider_of(params.provider);
        let fingerprint = key_fingerprint(caller, &group, provider, &params.api_key);
        let key = ProviderKey::new(params.api_key);
        let command = Command {
            area: self,
            kept,
            caller,
            named: kept_request(caller, &params.request_id),
            request: params.request_id,
            expected,
            change: ModelAccountChange::KeySet { group, provider },
            fingerprint,
        };
        if let Some(answer) = command.repeated().await? {
            return Ok(answer);
        }
        self.root_above(caller, command.change.group()).await?;
        let mut gateways = kept.providers.iter();
        let gateway = gateways
            .find(|gateway| gateway.provider() == provider)
            .ok_or(NotRead::Unavailable)?;
        match gateway.probe(&key).await {
            KeyProbe::Accepted => Ok(command.run(Some(&key)).await?),
            KeyProbe::Rejected => Err(Refused::Because(ModelAccountSetKeyError::ModelKeyRejected)),
            KeyProbe::Unanswered => Err(Refused::Because(
                ModelAccountSetKeyError::ModelProviderUnanswered,
            )),
        }
    }
}

#[async_trait]
impl Handle<ModelAccountClearKey> for ModelAccountsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ModelAccountClearKeyParams,
    ) -> Result<ModelAccountChangeResult, Refused<ModelAccountClearKeyError>> {
        let kept = self.kept()?;
        let expected = at_revision(&params.request_id, params.revision)?;
        let group = group_named(params.group_id)?;
        let provider = told::provider_of(params.provider);
        let command = Command {
            area: self,
            kept,
            caller,
            named: kept_request(caller, &params.request_id),
            request: params.request_id,
            expected,
            change: ModelAccountChange::KeyCleared { group, provider },
            fingerprint: String::new(),
        };
        Ok(command.run(None).await?)
    }
}
