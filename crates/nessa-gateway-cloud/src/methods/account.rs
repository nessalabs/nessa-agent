use std::sync::Arc;

use nessa_cloud_contract::{Account, Plan};
use nessa_contract_cloud::methods::AccountKeyApprove;
use nessa_contract_cloud::shapes::{
    CloudUsage, CloudUsageAmount, CloudUsageErrorCode, NessaCloudAccount, NessaCloudDirectoryState,
    NessaCloudErrorCode, NessaCloudSignInCause, NessaCloudSignInState, NessaCloudStatus,
    NessaCloudTier,
};
use nessa_gateway_frame::Caller;
use nessa_product_values::NoParams;

use super::answers;
use super::asked::{carried, cloud_caller};
use super::its_person::ItsPerson;
use super::refusal::Refusal;
use crate::nessa_cloud::{
    application::{CloudError, CloudSignInView, CloudStatusView, NessaCloudConnections},
    directory::{application::NessaCloudDirectory, domain::DirectoryState},
    domain::{CloudAccount, ConnectEnd},
    usage::{CloudUsageReader, UsageRefusal},
};

pub struct ConnectedCloud {
    pub connections: Arc<NessaCloudConnections>,
    pub directory: Arc<NessaCloudDirectory>,
    pub usage: Arc<CloudUsageReader>,
}

pub struct AccountArea {
    pub cloud: Option<ConnectedCloud>,
    pub its_person: ItsPerson,
}

answers! {
    AccountArea {
        NessaCloudStatus => status,
        NessaCloudSignIn => sign_in,
        NessaCloudCancelSignIn => cancel_sign_in,
        NessaCloudDisconnect => disconnect,
        NessaCloudUsage => used,
    }
}

type Answered = Result<NessaCloudStatus, Refusal>;

async fn status(area: &AccountArea, caller: &Caller, _: NoParams) -> Answered {
    let cloud = area.cloud()?;
    let seen = cloud.connections.status().await;
    Ok(area.shown(cloud, caller, seen.map_err(refused)?).await)
}

async fn sign_in(area: &AccountArea, caller: &Caller, _: NoParams) -> Answered {
    let cloud = area.cloud()?;
    let started = cloud
        .connections
        .start_sign_in(cloud_caller(caller.session()));
    Ok(area
        .shown(cloud, caller, started.await.map_err(not_changed)?)
        .await)
}

async fn cancel_sign_in(area: &AccountArea, caller: &Caller, _: NoParams) -> Answered {
    let cloud = area.cloud()?;
    let ended = cloud
        .connections
        .cancel_sign_in(cloud_caller(caller.session()));
    Ok(area
        .shown(cloud, caller, ended.await.map_err(not_changed)?)
        .await)
}

async fn disconnect(area: &AccountArea, caller: &Caller, _: NoParams) -> Answered {
    let cloud = area.cloud()?;
    let ended = cloud.connections.disconnect(cloud_caller(caller.session()));
    Ok(area
        .shown(cloud, caller, ended.await.map_err(not_changed)?)
        .await)
}

async fn used(area: &AccountArea, _: &Caller, _: NoParams) -> Result<CloudUsage, Refusal> {
    let refused = |code: CloudUsageErrorCode| Refusal::own(code.as_str());
    let read = area.cloud()?.usage.read().await;
    let account = read.map_err(|why| {
        refused(match why {
            UsageRefusal::VaultLocked => CloudUsageErrorCode::VaultLocked,
            UsageRefusal::NotConnected => CloudUsageErrorCode::NessaCloudNotConnected,
            UsageRefusal::Unavailable => CloudUsageErrorCode::NessaCloudUpstreamUnavailable,
        })
    })?;
    usage(account).ok_or(refused(CloudUsageErrorCode::NessaCloudUpstreamUnavailable))
}

impl AccountArea {
    fn cloud(&self) -> Result<&ConnectedCloud, Refusal> {
        self.cloud.as_ref().ok_or(Refusal::own(
            NessaCloudErrorCode::NessaCloudNotConfigured.as_str(),
        ))
    }

    async fn shown(
        &self,
        cloud: &ConnectedCloud,
        caller: &Caller,
        mut view: CloudStatusView,
    ) -> NessaCloudStatus {
        if let CloudStatusView::Disconnected { sign_in }
        | CloudStatusView::Connected { sign_in, .. } = &mut view
        {
            self.without_anothers_page(caller, sign_in).await;
        }
        told(view, Some(to_wire_directory(cloud.directory.state())))
    }

    async fn without_anothers_page(&self, caller: &Caller, sign_in: &mut Option<CloudSignInView>) {
        let Some(CloudSignInView::Waiting { by, url, .. }) = sign_in else {
            return;
        };
        let asked = self
            .its_person
            .is::<AccountKeyApprove>(caller.session(), by.clone());
        if !matches!(asked.await, Ok(true)) {
            url.clear();
        }
    }
}

fn refused(error: CloudError) -> Refusal {
    Refusal::own(
        match error {
            CloudError::VaultLocked => NessaCloudErrorCode::VaultLocked,
            CloudError::StorageUnavailable => NessaCloudErrorCode::NessaCloudStorageUnavailable,
            CloudError::AuditUnavailable => NessaCloudErrorCode::NessaCloudAuditUnavailable,
            CloudError::CallbackUnavailable => NessaCloudErrorCode::NessaCloudCallbackUnavailable,
        }
        .as_str(),
    )
}

fn not_changed(error: CloudError) -> Refusal {
    let is_sure = matches!(error, CloudError::CallbackUnavailable);
    let refusal = refused(error);
    if is_sure {
        refusal
    } else {
        refusal.perhaps_done()
    }
}

fn to_wire_cause(end: ConnectEnd) -> NessaCloudSignInCause {
    match end {
        ConnectEnd::Denied => NessaCloudSignInCause::Denied,
        ConnectEnd::Expired => NessaCloudSignInCause::Expired,
        ConnectEnd::Rejected => NessaCloudSignInCause::Rejected,
        ConnectEnd::VaultLocked => NessaCloudSignInCause::VaultLocked,
        ConnectEnd::CloudUnreachable => NessaCloudSignInCause::NessaCloudUnreachable,
        ConnectEnd::SignedOutByCloud => NessaCloudSignInCause::SignedOutByNessaCloud,
        ConnectEnd::StoreUnavailable => NessaCloudSignInCause::NessaCloudStorageUnavailable,
        ConnectEnd::AuditUnavailable => NessaCloudSignInCause::NessaCloudAuditUnavailable,
    }
}

fn to_wire_sign_in(sign_in: CloudSignInView) -> NessaCloudSignInState {
    match sign_in {
        CloudSignInView::Waiting { url, .. } => NessaCloudSignInState {
            state: "waiting".into(),
            url: (!url.is_empty()).then_some(url),
            cause: None,
            run_id: None,
        },
        CloudSignInView::Failed { cause, run } => NessaCloudSignInState {
            state: "failed".into(),
            url: None,
            cause: Some(to_wire_cause(cause)),
            run_id: run.map(|run| run.as_str().to_owned()),
        },
    }
}

fn to_wire_account(account: CloudAccount) -> NessaCloudAccount {
    NessaCloudAccount {
        account: account.id().to_owned(),
        name: account.name().map(str::to_owned),
        email: account.email().map(str::to_owned),
    }
}

fn to_wire_directory(state: DirectoryState) -> NessaCloudDirectoryState {
    match state {
        DirectoryState::Listed { at_ms, .. } => NessaCloudDirectoryState {
            state: "listed".into(),
            listed_at_ms: Some(at_ms),
            reason: None,
        },
        DirectoryState::NotListed(reason) => NessaCloudDirectoryState {
            state: "notListed".into(),
            listed_at_ms: None,
            reason: Some(reason.as_str().into()),
        },
    }
}

fn told(view: CloudStatusView, directory: Option<NessaCloudDirectoryState>) -> NessaCloudStatus {
    match view {
        CloudStatusView::Locked => NessaCloudStatus {
            state: "locked".into(),
            account: None,
            sign_in: None,
            directory: None,
        },
        CloudStatusView::Disconnected { sign_in } => NessaCloudStatus {
            state: "disconnected".into(),
            account: None,
            sign_in: sign_in.map(to_wire_sign_in),
            directory: None,
        },
        CloudStatusView::Connected { account, sign_in } => NessaCloudStatus {
            state: "connected".into(),
            account: Some(to_wire_account(account)),
            sign_in: sign_in.map(to_wire_sign_in),
            directory,
        },
    }
}

fn usage(account: Account) -> Option<CloudUsage> {
    let Account {
        account,
        username,
        needs_username,
        plan,
        tier,
        guards,
        used,
        on,
        read_at_ms,
        ..
    } = account;
    Some(CloudUsage {
        account,
        username,
        needs_username,
        tier: match plan {
            Plan::Free => NessaCloudTier::Free,
            Plan::Pro => NessaCloudTier::Pro,
            Plan::Max => NessaCloudTier::Max,
            Plan::Custom => NessaCloudTier::Custom,
        },
        publishing: if on.publishing { "allowed" } else { "paused" }.into(),
        pages: amount(used.pages, tier.pages)?,
        live_seconds: amount(used.live_seconds_this_month, guards.live_seconds_per_month)?,
        stored_bytes: amount(used.stored_bytes, tier.stored_bytes)?,
        publishes_today: amount(used.publishes_today, guards.publishes_per_day)?,
        live_bytes: carried(guards.live_bytes)?,
        page_bytes: carried(guards.page_bytes)?,
        read_at: carried(read_at_ms)?,
    })
}

fn amount(used: u64, limit: u64) -> Option<CloudUsageAmount> {
    Some(CloudUsageAmount {
        used: carried(used)?,
        limit: Some(carried(limit)?),
    })
}
