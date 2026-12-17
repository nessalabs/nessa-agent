use nessa_gateway::github::application::{
    account_step, poll_step, AccountStep, DeviceAuthorization, GithubApi, PollStep,
};
use nessa_gateway::github::domain::{ConnectEnd, GithubAccount, GithubSignIn};
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Generation(pub u64);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignInState {
    pub generation: Generation,
    pub sign_in: Option<GithubSignIn>,
}

pub trait SignInStore: Send + Sync {
    fn load(&self) -> Result<SignInState, StoreFailed>;
    fn save(&self, expected: Generation, sign_in: &GithubSignIn) -> Result<bool, StoreFailed>;
    fn refresh(
        &self,
        generation: Generation,
        expected: &GithubSignIn,
        next: &GithubSignIn,
    ) -> Result<Option<GithubSignIn>, StoreFailed>;
    fn sign_out(&self) -> Result<(), StoreFailed>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StoreFailed;

const MIN_INTERVAL: Duration = Duration::from_secs(1);

pub async fn sign_in(
    api: &dyn GithubApi,
    store: &dyn SignInStore,
    show: &mut (dyn FnMut(&DeviceAuthorization) + Send),
) -> Result<GithubAccount, ConnectEnd> {
    let started = store
        .load()
        .map_err(|_| ConnectEnd::StoreUnavailable)?
        .generation;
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
        let kept = store
            .save(
                started,
                &GithubSignIn {
                    account: account.clone(),
                    token,
                    refresh_token,
                },
            )
            .map_err(|_| ConnectEnd::StoreUnavailable)?;
        return if kept {
            Ok(account)
        } else {
            Err(ConnectEnd::Cancelled)
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use nessa_gateway::github::application::{ApiFailure, DeviceCode, GithubResponse, PollAnswer};
    use nessa_gateway::github::domain::{AccessToken, GithubReadKind, GithubRepository};
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct Memory(Mutex<(u64, Option<GithubSignIn>)>);

    impl SignInStore for Memory {
        fn load(&self) -> Result<SignInState, StoreFailed> {
            let held = self.0.lock().unwrap();
            Ok(SignInState {
                generation: Generation(held.0),
                sign_in: held.1.clone(),
            })
        }
        fn save(&self, expected: Generation, sign_in: &GithubSignIn) -> Result<bool, StoreFailed> {
            let mut held = self.0.lock().unwrap();
            if held.0 != expected.0 {
                return Ok(false);
            }
            *held = (held.0 + 1, Some(sign_in.clone()));
            Ok(true)
        }
        fn refresh(
            &self,
            _: Generation,
            _: &GithubSignIn,
            _: &GithubSignIn,
        ) -> Result<Option<GithubSignIn>, StoreFailed> {
            Err(StoreFailed)
        }
        fn sign_out(&self) -> Result<(), StoreFailed> {
            let mut held = self.0.lock().unwrap();
            *held = (held.0 + 1, None);
            Ok(())
        }
    }

    struct Approving {
        store: Arc<Memory>,
        sign_out_first: bool,
    }

    #[async_trait]
    impl GithubApi for Approving {
        async fn request_device_code(&self) -> Result<DeviceAuthorization, ApiFailure> {
            Ok(DeviceAuthorization {
                device_code: DeviceCode("device".into()),
                user_code: "CODE".into(),
                verification_uri: "https://github.com/login/device".into(),
                expires_in: Duration::from_secs(60),
                interval: Duration::from_secs(1),
            })
        }
        async fn poll(&self, _: &DeviceCode) -> Result<PollAnswer, ApiFailure> {
            Ok(PollAnswer::Granted(
                AccessToken::new("token".into()).unwrap(),
            ))
        }
        async fn account(&self, _: &AccessToken) -> Result<GithubAccount, ApiFailure> {
            if self.sign_out_first {
                self.store.sign_out().unwrap();
            }
            Ok(GithubAccount {
                id: 7,
                login: "octo".into(),
            })
        }
        async fn read_repository(
            &self,
            _: &AccessToken,
            _: &GithubRepository,
            _: GithubReadKind,
            _: Option<&str>,
        ) -> GithubResponse {
            unreachable!()
        }
    }

    async fn run(sign_out_first: bool) -> (Result<GithubAccount, ConnectEnd>, SignInState) {
        let store = Arc::new(Memory::default());
        let api = Approving {
            store: store.clone(),
            sign_out_first,
        };
        let end = sign_in(&api, store.as_ref(), &mut |_| {}).await;
        (end, store.load().unwrap())
    }

    #[tokio::test]
    async fn a_sign_in_is_kept_when_nothing_changed_since_it_started() {
        let (end, state) = run(false).await;
        assert_eq!(end.unwrap().id, 7);
        assert_eq!(state.sign_in.unwrap().account.id, 7);
    }

    #[tokio::test]
    async fn a_sign_out_while_the_sign_in_finishes_wins() {
        let (end, state) = run(true).await;
        assert_eq!(end, Err(ConnectEnd::Cancelled));
        assert_eq!(state.sign_in, None);
    }
}
