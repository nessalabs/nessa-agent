use nessa_gateway::github::application::{
    account_step, poll_step, AccountStep, DeviceAuthorization, GithubApi, PollStep,
};
use nessa_gateway::github::domain::{ConnectEnd, GithubAccount, GithubSignIn};
use std::time::Duration;

pub trait SignInStore: Send + Sync {
    fn load(&self) -> Result<Option<GithubSignIn>, StoreFailed>;
    fn save(&self, sign_in: &GithubSignIn) -> Result<(), StoreFailed>;
    fn replace(&self, expected: &GithubSignIn, next: &GithubSignIn) -> Result<bool, StoreFailed>;
    fn delete(&self) -> Result<(), StoreFailed>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StoreFailed;

const MIN_INTERVAL: Duration = Duration::from_secs(1);

pub async fn sign_in(
    api: &dyn GithubApi,
    store: &dyn SignInStore,
    show: &mut (dyn FnMut(&DeviceAuthorization) + Send),
) -> Result<GithubAccount, ConnectEnd> {
    let authorization = api
        .request_device_code()
        .await
        .map_err(|_| ConnectEnd::Unreachable)?;
    show(&authorization);
    let deadline = nessa_timer::clock::now() + authorization.expires_in;
    let mut interval = authorization.interval.max(MIN_INTERVAL);
    let mut granted = None;
    loop {
        if nessa_timer::clock::now() + interval > deadline {
            return Err(if granted.is_some() {
                ConnectEnd::Unreachable
            } else {
                ConnectEnd::Expired
            });
        }
        nessa_timer::clock::sleep(interval).await;
        let (token, refresh_token) = match granted.clone() {
            Some(held) => held,
            None => match poll_step(api.poll(&authorization.device_code).await, interval) {
                PollStep::Wait(next) => {
                    interval = next;
                    continue;
                }
                PollStep::End(end) => return Err(end),
                PollStep::Granted {
                    token,
                    refresh_token,
                } => {
                    granted = Some((token.clone(), refresh_token.clone()));
                    (token, refresh_token)
                }
            },
        };
        let account = match account_step(api.account(&token).await) {
            AccountStep::Signed(account) => account,
            AccountStep::AskAgain => continue,
            AccountStep::End(end) => return Err(end),
        };
        store
            .save(&GithubSignIn {
                account: account.clone(),
                token,
                refresh_token,
            })
            .map_err(|_| ConnectEnd::StoreUnavailable)?;
        return Ok(account);
    }
}
