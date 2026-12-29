use std::sync::Arc;

use async_trait::async_trait;
use nessa_account_key::application::{
    AccountKeeper, Caller as KeyCaller, Initiator, KeySecret as AccountKeySecret, Order,
};
use nessa_account_key::domain::{AccountKeyProblem, KeyServiceProblem};
use nessa_cloud_contract::{KeyRef, KeyUse};
use nessa_publish::application::{Caller, KeyProblem, KeySecret, PageKeys};
use nessa_shared_docs::domain::{is_link_key, key_for_link, key_for_room};

pub struct AccountPageKeys {
    keeper: Option<Arc<AccountKeeper>>,
}

impl AccountPageKeys {
    #[must_use]
    pub fn new(keeper: Option<Arc<AccountKeeper>>) -> Self {
        Self { keeper }
    }

    fn keeper(&self) -> Result<&AccountKeeper, AccountKeyProblem> {
        let off = KeyServiceProblem::Unavailable;
        self.keeper.as_deref().ok_or(off.into())
    }

    async fn order(&self, caller: &Caller, account: &str) -> Result<Order, AccountKeyProblem> {
        let person = Initiator::Person(KeyCaller {
            organization_id: caller.organization.clone(),
            principal_id: caller.principal.clone(),
            credential_id: caller.credential.clone(),
            agent: caller.agent.clone(),
        });
        let order = self.keeper()?.admits(person).await?;
        if order.session().account != account {
            return Err(AccountKeyProblem::NotConnected);
        }
        Ok(order)
    }

    async fn can_make(&self, caller: &Caller, account: &str) -> Result<(), AccountKeyProblem> {
        let order = self.order(caller, account).await?;
        self.keeper()?.can_make_keys(&order).await
    }

    async fn key(
        &self,
        caller: &Caller,
        account: &str,
        name: &str,
    ) -> Result<AccountKeySecret, AccountKeyProblem> {
        let order = self.order(caller, account).await?;
        let keys = self.keeper()?.keys();
        keys.artifact_key_for(order, name, KeyUse::Page).await
    }

    async fn shared_key(
        &self,
        caller: &Caller,
        account: &str,
        owner: &str,
        (name, version): (&str, Option<u32>),
    ) -> Result<AccountKeySecret, AccountKeyProblem> {
        self.order(caller, account).await?;
        let keys = self.keeper()?.keys();
        keys.open_artifact_key(owner, name, KeyUse::Page, version)
            .await
    }
}

fn problem(problem: AccountKeyProblem) -> KeyProblem {
    tracing::warn!(cause = problem.cause(), "a page's key could not be used");
    use AccountKeyProblem as Problem;
    match problem {
        Problem::VaultLocked | Problem::NeedsUnlock => KeyProblem::Locked,
        Problem::Missing | Problem::Replaced { .. } => KeyProblem::Missing,
        Problem::NotConnected | Problem::Service(KeyServiceProblem::SignInRequired) => {
            KeyProblem::NotConnected
        }
        Problem::StorageUnavailable | Problem::NoRandomness => KeyProblem::StorageUnavailable,
        Problem::AuditUnavailable => KeyProblem::AuditUnavailable,
        Problem::Service(_)
        | Problem::KeyChanging
        | Problem::NotTrusted
        | Problem::KeyNotFound
        | Problem::NotAllowed
        | Problem::AlreadyExists
        | Problem::RecoveryCodeNeeded
        | Problem::RecoveryCodeMissing
        | Problem::RecoveryCodeWrong
        | Problem::ApprovalNotFound
        | Problem::ApprovalNumberWrong
        | Problem::DeviceNotFound
        | Problem::LastDevice
        | Problem::NessaCannotHelp
        | Problem::PersonChanged { .. }
        | Problem::PersonNotFound
        | Problem::TooManyPeople => KeyProblem::Unavailable,
    }
}

fn held(found: Result<AccountKeySecret, AccountKeyProblem>) -> Result<KeySecret, KeyProblem> {
    let AccountKeySecret { key, secret } = found.map_err(problem)?;
    Ok(KeySecret { key, secret })
}

#[async_trait]
impl PageKeys for AccountPageKeys {
    async fn ready(&self, caller: &Caller, account: &str) -> Result<(), KeyProblem> {
        self.can_make(caller, account).await.map_err(problem)
    }

    async fn key_for_room(
        &self,
        caller: &Caller,
        account: &str,
        room: &str,
    ) -> Result<KeySecret, KeyProblem> {
        let made = self.key(caller, account, &key_for_room(room)).await;
        held(made)
    }

    async fn shared_key_for_room(
        &self,
        caller: &Caller,
        account: &str,
        owner: &str,
        room: &str,
    ) -> Result<KeySecret, KeyProblem> {
        let name = key_for_room(room);
        let named = (name.as_str(), None);
        held(self.shared_key(caller, account, owner, named).await)
    }

    async fn key_for_link(
        &self,
        caller: &Caller,
        account: &str,
        page: &str,
        revision: u64,
    ) -> Result<KeySecret, KeyProblem> {
        let name = key_for_link(page, revision);
        held(self.key(caller, account, &name).await)
    }

    async fn key_in_link(
        &self,
        caller: &Caller,
        account: &str,
        owner: &str,
        page: &str,
        key: &KeyRef,
    ) -> Result<KeySecret, KeyProblem> {
        if !is_link_key(page, &key.key) {
            return held(Err(AccountKeyProblem::NotTrusted));
        }
        let named = (key.key.as_str(), Some(key.version));
        held(self.shared_key(caller, account, owner, named).await)
    }
}
