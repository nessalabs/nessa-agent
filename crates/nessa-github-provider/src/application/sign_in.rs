//! The provider's own GitHub sign-in: the Nessa GitHub App's device flow,
//! kept in the provider's data directory. The gateway never holds or passes
//! a GitHub token for issues.
use nessa_gateway::github::application::{DeviceAuthorization, GithubApi, PollAnswer};
use nessa_gateway::github::domain::{ConnectEnd, GithubAccount, GithubSignIn};
use std::time::Duration;

/// Where the sign-in is kept. A write returns only once it is durable.
pub trait SignInStore: Send + Sync {
    fn load(&self) -> Result<Option<GithubSignIn>, StoreFailed>;
    fn save(&self, sign_in: &GithubSignIn) -> Result<(), StoreFailed>;
    fn delete(&self) -> Result<(), StoreFailed>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StoreFailed;

/// The fastest the provider polls, whatever GitHub asks.
const MIN_INTERVAL: Duration = Duration::from_secs(1);

/// Ask GitHub for a code, hand it to `show`, and wait until the person
/// approves it on GitHub. The token is saved before the account is returned.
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
    loop {
        if nessa_timer::clock::now() + interval > deadline {
            return Err(ConnectEnd::Expired);
        }
        nessa_timer::clock::sleep(interval).await;
        let (token, refresh_token) = match api.poll(&authorization.device_code).await {
            Ok(PollAnswer::Pending) | Err(_) => continue,
            Ok(PollAnswer::SlowDown { interval: next }) => {
                interval = next.max(MIN_INTERVAL);
                continue;
            }
            Ok(PollAnswer::Granted(token)) => (token, None),
            Ok(PollAnswer::GrantedWithRefresh {
                token,
                refresh_token,
            }) => (token, Some(refresh_token)),
            Ok(PollAnswer::Expired) => return Err(ConnectEnd::Expired),
            Ok(PollAnswer::Denied) => return Err(ConnectEnd::Denied),
        };
        let account = api
            .account(&token)
            .await
            .map_err(|_| ConnectEnd::Unreachable)?;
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
