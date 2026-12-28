use async_trait::async_trait;
use nessa_contract_work::methods::{
    GithubCancelConnect, GithubConnect, GithubDisconnect, GithubGetStatus, GithubSetLiveEvents,
};
use nessa_contract_work::methods::{
    GithubCancelConnectError, GithubConnectError, GithubDisconnectError, GithubGetStatusError,
    GithubSetLiveEventsError,
};
use nessa_contract_work::shapes::{
    GithubAccount, GithubCode, GithubConnectEnd, GithubConnectState, GithubConnection,
    GithubLiveEvents as LiveEventsTold, GithubSetLiveEventsParams,
};
use nessa_gateway_frame::{reason, Caller, Handle, Refused};
use nessa_github::domain::{ConnectEnd, GithubStatus as Standing};
use nessa_github_access::{GithubCaller, GithubError};
use nessa_product_values::NoParams;
use nessa_product_values::SharedRefusal;
use serde_json::json;

use super::area::{Desk, Github, LiveChoice, LiveEvents, LiveUnread, NotChosen, Unlock};
use super::refusals::AboutTheSignIn;

pub(super) fn github_caller(caller: &Caller) -> GithubCaller {
    GithubCaller {
        organization_id: caller.organization().as_str().to_owned(),
        principal_id: caller.principal().as_str().to_owned(),
        credential_id: caller.credential().as_str().to_owned(),
    }
}

fn initiator(caller: &GithubCaller) -> String {
    json!({
        "organizationId": caller.organization_id,
        "principalId": caller.principal_id,
        "credentialId": caller.credential_id,
    })
    .to_string()
}

async fn told<E: AboutTheSignIn>(
    github: &Github,
    standing: Standing,
) -> Result<GithubConnection, E> {
    let mut told = connection(standing, &github.install_url);
    if let Some(live) = &github.live {
        let now = live.now().await.map_err(|unread| match unread {
            LiveUnread::VaultLocked => E::VAULT_LOCKED,
            LiveUnread::Unavailable => E::LIVE_UNAVAILABLE,
        })?;
        told.live_events = Some(LiveEventsTold {
            enabled: now.enabled,
            repositories: now.repositories as u64,
            gaps: now.gaps as u64,
        });
    }
    Ok(told)
}

async fn choose<E: AboutTheSignIn>(
    live: &dyn LiveEvents,
    choice: LiveChoice,
    full: E,
) -> Result<(), Refused<E>> {
    live.choose(choice).await.map_err(|refused| match refused {
        NotChosen::Full => Refused::Because(full),
        NotChosen::VaultLocked => Refused::Because(E::VAULT_LOCKED),
        NotChosen::Refused => Refused::Because(E::LIVE_UNAVAILABLE),
        NotChosen::Lost => Refused::Unknown(E::LIVE_UNAVAILABLE),
    })
}

fn unlocked<E: AboutTheSignIn>(unlock: Unlock) -> Result<u64, Refused<E>> {
    unlock.generation().ok_or(Refused::Because(E::VAULT_LOCKED))
}

impl Desk {
    fn still<E: AboutTheSignIn>(&self, unlock: Unlock) -> Result<(), Refused<E>> {
        self.read_within(unlock, Ok(()))
    }

    fn still_after_a_change<E: AboutTheSignIn>(&self, unlock: Unlock) -> Result<(), Refused<E>> {
        self.written_within(unlock, Ok(()))
    }
}

#[async_trait]
impl Handle<GithubGetStatus> for Desk {
    async fn handle(
        &self,
        _: &Caller,
        _: NoParams,
    ) -> Result<GithubConnection, Refused<GithubGetStatusError>> {
        let (github, unlock) = self.open()?;
        let _change = self.changes.lock().await;
        self.still(unlock)?;
        told(github, github.connections.status())
            .await
            .map_err(Refused::Because)
    }
}

#[async_trait]
impl Handle<GithubSetLiveEvents> for Desk {
    async fn handle(
        &self,
        caller: &Caller,
        params: GithubSetLiveEventsParams,
    ) -> Result<GithubConnection, Refused<GithubSetLiveEventsError>> {
        let (github, unlock) = self.open()?;
        let _change = self.changes.lock().await;
        self.still(unlock)?;
        let live = github.live.as_deref().ok_or(Refused::Because(
            GithubSetLiveEventsError::GithubLiveUnavailable,
        ))?;
        let choice = LiveChoice {
            generation: unlocked(unlock)?,
            enabled: params.enabled,
            accept_gaps: params.accept_gaps.unwrap_or(false),
            initiator: initiator(&github_caller(caller)),
        };
        choose(
            live,
            choice,
            GithubSetLiveEventsError::GithubLiveLimitReached,
        )
        .await?;
        self.still_after_a_change(unlock)?;
        told(github, github.connections.status())
            .await
            .map_err(Refused::Unknown)
    }
}

#[async_trait]
impl Handle<GithubConnect> for Desk {
    async fn handle(
        &self,
        caller: &Caller,
        _: NoParams,
    ) -> Result<GithubConnection, Refused<GithubConnectError>> {
        let (github, unlock) = self.open()?;
        let _change = self.changes.lock().await;
        self.still(unlock)?;
        let standing = github
            .connections
            .connect(github_caller(caller))
            .await
            .map_err(|error| {
                Refused::nothing_done(match error {
                    GithubError::Unreachable => reason!(GithubConnectError, GithubUnreachable),
                    GithubError::Rejected => reason!(GithubConnectError, GithubRejected),
                    GithubError::StoreUnavailable => reason!(GithubConnectError, Unavailable),
                    GithubError::AuditUnavailable => reason!(GithubConnectError, AuditUnavailable),
                })
            })?;
        told(github, standing).await.map_err(Refused::Unknown)
    }
}

#[async_trait]
impl Handle<GithubCancelConnect> for Desk {
    async fn handle(
        &self,
        caller: &Caller,
        _: NoParams,
    ) -> Result<GithubConnection, Refused<GithubCancelConnectError>> {
        let (github, unlock) = self.open()?;
        let _change = self.changes.lock().await;
        self.still(unlock)?;
        let standing = github
            .connections
            .cancel(github_caller(caller))
            .await
            .map_err(|error| match error {
                GithubError::AuditUnavailable => {
                    Refused::Unknown(GithubCancelConnectError::AuditUnavailable)
                }
                GithubError::StoreUnavailable
                | GithubError::Unreachable
                | GithubError::Rejected => Refused::UnknownShared(SharedRefusal::Unavailable),
            })?;
        told(github, standing).await.map_err(Refused::Unknown)
    }
}

#[async_trait]
impl Handle<GithubDisconnect> for Desk {
    async fn handle(
        &self,
        caller: &Caller,
        _: NoParams,
    ) -> Result<GithubConnection, Refused<GithubDisconnectError>> {
        let (github, unlock) = self.open()?;
        let _change = self.changes.lock().await;
        self.still(unlock)?;
        let caller = github_caller(caller);
        if let Some(live) = github.live.as_deref() {
            let off = LiveChoice {
                generation: unlocked(unlock)?,
                enabled: false,
                accept_gaps: false,
                initiator: initiator(&caller),
            };
            choose(live, off, GithubDisconnectError::GithubLiveUnavailable).await?;
            self.still_after_a_change(unlock)?;
        }
        let standing =
            github
                .connections
                .disconnect(caller)
                .await
                .map_err(|error| match error {
                    GithubError::AuditUnavailable => {
                        Refused::Unknown(GithubDisconnectError::AuditUnavailable)
                    }
                    GithubError::StoreUnavailable
                    | GithubError::Unreachable
                    | GithubError::Rejected => Refused::UnknownShared(SharedRefusal::Unavailable),
                })?;
        told(github, standing).await.map_err(Refused::Unknown)
    }
}

fn end(end: ConnectEnd) -> GithubConnectEnd {
    match end {
        ConnectEnd::Expired => GithubConnectEnd::Expired,
        ConnectEnd::Denied => GithubConnectEnd::Denied,
        ConnectEnd::Cancelled => GithubConnectEnd::Cancelled,
        ConnectEnd::Rejected => GithubConnectEnd::Rejected,
        ConnectEnd::Unreachable => GithubConnectEnd::Unreachable,
        ConnectEnd::StoreUnavailable => GithubConnectEnd::StoreUnavailable,
        ConnectEnd::AuditUnavailable => GithubConnectEnd::AuditUnavailable,
    }
}

fn connection(status: Standing, install_url: &str) -> GithubConnection {
    let mut wire = GithubConnection {
        live_events: None,
        state: GithubConnectState::SignedOut,
        account: None,
        code: None,
        last: None,
        unrecorded: None,
        install_url: install_url.to_owned(),
    };
    match status {
        Standing::SignedOut { last, unrecorded } => {
            wire.last = last.map(end);
            wire.unrecorded = unrecorded.then_some(true);
        }
        Standing::Connecting {
            user_code,
            verification_uri,
            expires_in_seconds,
        } => {
            wire.state = GithubConnectState::Connecting;
            wire.code = Some(GithubCode {
                user_code,
                verification_uri,
                expires_in_seconds,
            });
        }
        Standing::Connected {
            account,
            unrecorded,
        } => {
            wire.unrecorded = unrecorded.then_some(true);
            wire.state = GithubConnectState::Connected;
            wire.account = Some(GithubAccount {
                id: account.id,
                login: account.login,
            });
        }
    }
    wire
}
