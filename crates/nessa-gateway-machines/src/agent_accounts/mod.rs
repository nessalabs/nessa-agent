use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth::application::ports::{AccessReader, Clock};
use nessa_auth::application::session::ReadCurrentSession;
use nessa_auth::domain::MembershipRole;
use nessa_contract_machines::methods::{
    AgentAccountAdd, AgentAccountList, AgentAccountRemove, AgentAccountRename,
    AgentAccountSetDefault, AgentAccountSetKey, AgentAccountSignInCommand,
};
use nessa_contract_machines::methods::{
    AgentAccountAddError, AgentAccountListError, AgentAccountRemoveError, AgentAccountRenameError,
    AgentAccountSetDefaultError, AgentAccountSetKeyError, AgentAccountSignInCommandError,
};
use nessa_contract_machines::shapes::{
    AgentAccount as Told, AgentAccountAddParams, AgentAccountListResult, AgentAccountRemoveParams,
    AgentAccountRenameParams, AgentAccountSetDefaultParams, AgentAccountSetKeyParams,
    AgentAccountSignInCommandParams, AgentAccountSignInCommandResult, AgentAccountVariable,
};
use nessa_gateway_frame::{Caller, Handle, Refused, Routes};
use nessa_product_values::shapes::EmptyResult;
use nessa_product_values::{NoParams, SharedRefusal};
use nessa_types::agents::accounts::AgentAccountId;
use nessa_types::agents::AgentId;
use zeroize::Zeroizing;

use crate::agents::application::{
    AccountCaller, AccountCommandError, AddAccount, AgentAccounts, SetKey, SignInCommand,
};
use crate::agents::domain::accounts::AgentAccount;
use crate::refusing::already_changed;

mod refusals;
mod told;

use refusals::OfAccounts;

pub struct AgentAccountsArea {
    pub accounts: Option<Arc<AgentAccounts>>,
    pub access: Arc<dyn AccessReader>,
    pub clock: Arc<dyn Clock>,
}

impl AgentAccountsArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<AgentAccountList, _>(&area)
            .on::<AgentAccountAdd, _>(&area)
            .on::<AgentAccountRename, _>(&area)
            .on::<AgentAccountSetDefault, _>(&area)
            .on::<AgentAccountSetKey, _>(&area)
            .on::<AgentAccountRemove, _>(&area)
            .on::<AgentAccountSignInCommand, _>(&area)
    }

    async fn asked_by<E: OfAccounts>(
        &self,
        caller: &Caller,
    ) -> Result<(Registry, AccountCaller), Refused<E>> {
        let accounts = self
            .accounts
            .clone()
            .ok_or(Refused::Because(E::NONE_KEPT))?;
        let read = ReadCurrentSession {
            access: self.access.as_ref(),
            clock: self.clock.as_ref(),
        };
        let now = read.execute(caller.session()).await.map_err(|error| {
            Refused::Shared(if error.is_momentary() {
                SharedRefusal::Unavailable
            } else {
                SharedRefusal::NotAllowed
            })
        })?;
        let caller = AccountCaller {
            principal: now.credential.principal_id().clone(),
            role: match now.membership.role() {
                MembershipRole::Admin => "admin",
                MembershipRole::Member => "member",
            }
            .to_owned(),
            active: now.membership.is_active(),
            surface: now.credential.id().as_str().to_owned(),
        };
        Ok((Registry(accounts), caller))
    }
}

struct Registry(Arc<AgentAccounts>);

impl Registry {
    async fn asking<T: Send + 'static>(
        &self,
        ask: impl FnOnce(&Arc<AgentAccounts>) -> Result<T, AccountCommandError> + Send + 'static,
    ) -> Result<T, AccountCommandError> {
        let accounts = self.0.clone();
        nessa_telemetry::blocking(move || ask(&accounts))
            .await
            .unwrap_or(Err(AccountCommandError::Unavailable))
    }

    async fn changed<E>(
        &self,
        caller: AccountCaller,
        account: AgentAccount,
    ) -> Result<Told, Refused<E>>
    where
        Refused<E>: From<AccountCommandError>,
    {
        let view = self.asking(move |accounts| accounts.view(&caller, account));
        let view = view.await.map_err(|error| already_changed(error.into()))?;
        Ok(told::account(&view))
    }
}

fn agent<E>(name: &str) -> Result<AgentId, Refused<E>> {
    AgentId::parse(name).ok_or(Refused::Shared(SharedRefusal::InvalidRequest))
}

fn target<E>(name: &str, id: &str) -> Result<(AgentId, AgentAccountId), Refused<E>> {
    let id = AgentAccountId::parse(id);
    let id = id.map_err(|_| Refused::Shared(SharedRefusal::InvalidRequest))?;
    Ok((agent(name)?, id))
}

#[async_trait]
impl Handle<AgentAccountList> for AgentAccountsArea {
    async fn handle(
        &self,
        caller: &Caller,
        _: NoParams,
    ) -> Result<AgentAccountListResult, Refused<AgentAccountListError>> {
        let (registry, caller) = self.asked_by(caller).await?;
        let listed = registry
            .asking(move |accounts| accounts.list(&caller))
            .await?;
        let accounts = listed.iter().map(told::account).collect();
        Ok(AgentAccountListResult { accounts })
    }
}

#[async_trait]
impl Handle<AgentAccountAdd> for AgentAccountsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AgentAccountAddParams,
    ) -> Result<Told, Refused<AgentAccountAddError>> {
        let (registry, caller) = self.asked_by(caller).await?;
        let add = AddAccount {
            caller: caller.clone(),
            agent: agent(&params.agent)?,
            label: params.label,
            kind: told::kind(params.kind),
            request_id: params.request_id,
        };
        let added = registry.asking(move |accounts| accounts.add(add)).await?;
        registry.changed(caller, added).await
    }
}

#[async_trait]
impl Handle<AgentAccountRename> for AgentAccountsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AgentAccountRenameParams,
    ) -> Result<Told, Refused<AgentAccountRenameError>> {
        let (registry, caller) = self.asked_by(caller).await?;
        let (agent, id) = target(&params.agent, &params.id)?;
        let by = caller.clone();
        let renamed = registry.asking(move |accounts| {
            accounts.rename(&by, agent, &id, &params.label, params.expected_revision)
        });
        registry.changed(caller, renamed.await?).await
    }
}

#[async_trait]
impl Handle<AgentAccountSetDefault> for AgentAccountsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AgentAccountSetDefaultParams,
    ) -> Result<EmptyResult, Refused<AgentAccountSetDefaultError>> {
        let (registry, caller) = self.asked_by(caller).await?;
        let (agent, id) = target(&params.agent, &params.id)?;
        registry
            .asking(move |accounts| accounts.set_default(&caller, agent, &id))
            .await?;
        Ok(EmptyResult {})
    }
}

#[async_trait]
impl Handle<AgentAccountSetKey> for AgentAccountsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AgentAccountSetKeyParams,
    ) -> Result<Told, Refused<AgentAccountSetKeyError>> {
        let key = Zeroizing::new(params.key);
        let (registry, caller) = self.asked_by(caller).await?;
        let (agent, id) = target(&params.agent, &params.id)?;
        let by = caller.clone();
        let keyed = registry.asking(move |accounts| {
            accounts.set_key(SetKey {
                caller: &by,
                agent,
                id: &id,
                key: &key,
                expected_revision: params.expected_revision,
                request_id: &params.request_id,
            })
        });
        registry.changed(caller, keyed.await?).await
    }
}

#[async_trait]
impl Handle<AgentAccountRemove> for AgentAccountsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AgentAccountRemoveParams,
    ) -> Result<Told, Refused<AgentAccountRemoveError>> {
        let (registry, caller) = self.asked_by(caller).await?;
        let (agent, id) = target(&params.agent, &params.id)?;
        let by = caller.clone();
        let marked = registry.asking(move |accounts| {
            let marked = accounts.remove(&by, agent, &id, params.expected_revision)?;
            finish_in_the_background(accounts.clone(), agent, id);
            Ok(marked)
        });
        registry.changed(caller, marked.await?).await
    }
}

fn finish_in_the_background(accounts: Arc<AgentAccounts>, agent: AgentId, id: AgentAccountId) {
    std::mem::drop(nessa_telemetry::blocking(move || {
        if let Err(error) = accounts.finish_removal(agent, &id) {
            tracing::warn!(
                agent = agent.name(),
                ?error,
                "an account's removal stopped; the next start carries it on"
            );
        }
    }));
}

#[async_trait]
impl Handle<AgentAccountSignInCommand> for AgentAccountsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: AgentAccountSignInCommandParams,
    ) -> Result<AgentAccountSignInCommandResult, Refused<AgentAccountSignInCommandError>> {
        let (registry, caller) = self.asked_by(caller).await?;
        let (agent, id) = target(&params.agent, &params.id)?;
        let command =
            registry.asking(move |accounts| accounts.sign_in_command(&caller, agent, &id));
        Ok(in_words(command.await?).ok_or(AccountCommandError::Unavailable)?)
    }
}

fn in_words(command: SignInCommand) -> Option<AgentAccountSignInCommandResult> {
    let environment = command.environment.into_iter().map(|(name, value)| {
        let value = value.to_str()?.to_owned();
        Some(AgentAccountVariable { name, value })
    });
    Some(AgentAccountSignInCommandResult {
        program: command.program.to_str()?.to_owned(),
        args: command.args,
        environment: environment.collect::<Option<_>>()?,
    })
}
