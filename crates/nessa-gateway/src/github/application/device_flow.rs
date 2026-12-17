use super::ports::{ApiFailure, PollAnswer, RefreshedTokens};
use crate::github::domain::{AccessToken, ConnectEnd, GithubAccount, GithubSignIn};
use std::time::Duration;

#[derive(Debug, PartialEq, Eq)]
pub enum PollStep {
    Wait(Duration),
    Granted {
        token: AccessToken,
        refresh_token: Option<AccessToken>,
    },
    End(ConnectEnd),
}

pub fn poll_step(answer: Result<PollAnswer, ApiFailure>, interval: Duration) -> PollStep {
    match answer {
        Ok(PollAnswer::Pending)
        | Err(ApiFailure::Unreachable | ApiFailure::Malformed | ApiFailure::TooLarge) => {
            PollStep::Wait(interval)
        }
        Ok(PollAnswer::SlowDown { interval: slower }) => PollStep::Wait(slower.max(interval)),
        Ok(PollAnswer::Expired) => PollStep::End(ConnectEnd::Expired),
        Ok(PollAnswer::Denied) => PollStep::End(ConnectEnd::Denied),
        Err(ApiFailure::Rejected | ApiFailure::Unauthorized) => PollStep::End(ConnectEnd::Rejected),
        Ok(PollAnswer::Granted(token)) => PollStep::Granted {
            token,
            refresh_token: None,
        },
        Ok(PollAnswer::GrantedWithRefresh {
            token,
            refresh_token,
        }) => PollStep::Granted {
            token,
            refresh_token: Some(refresh_token),
        },
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum AccountStep {
    Signed(GithubAccount),
    AskAgain,
    End(ConnectEnd),
}

pub fn account_step(answer: Result<GithubAccount, ApiFailure>) -> AccountStep {
    match answer {
        Ok(account) => AccountStep::Signed(account),
        Err(ApiFailure::Rejected | ApiFailure::Unauthorized) => {
            AccountStep::End(ConnectEnd::Rejected)
        }
        Err(ApiFailure::Unreachable | ApiFailure::Malformed | ApiFailure::TooLarge) => {
            AccountStep::AskAgain
        }
    }
}

pub fn refreshed(sign_in: &GithubSignIn, tokens: RefreshedTokens) -> GithubSignIn {
    GithubSignIn {
        account: sign_in.account.clone(),
        token: tokens.token,
        refresh_token: tokens
            .refresh_token
            .or_else(|| sign_in.refresh_token.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slow_down_never_shortens_and_a_refused_app_ends_the_flow() {
        let five = Duration::from_secs(5);
        let slower = |seconds| {
            Ok(PollAnswer::SlowDown {
                interval: Duration::from_secs(seconds),
            })
        };
        assert_eq!(poll_step(slower(1), five), PollStep::Wait(five));
        assert_eq!(
            poll_step(slower(10), five),
            PollStep::Wait(Duration::from_secs(10))
        );
        assert_eq!(
            poll_step(Err(ApiFailure::Unreachable), five),
            PollStep::Wait(five)
        );
        assert_eq!(
            poll_step(Err(ApiFailure::Unauthorized), five),
            PollStep::End(ConnectEnd::Rejected)
        );
        assert_eq!(
            account_step(Err(ApiFailure::Malformed)),
            AccountStep::AskAgain
        );
    }

    #[test]
    fn a_refresh_without_a_new_refresh_token_keeps_the_old_one() {
        let token = |text: &str| AccessToken::new(text.into()).unwrap();
        let before = GithubSignIn {
            account: GithubAccount {
                id: 1,
                login: "a".into(),
            },
            token: token("old"),
            refresh_token: Some(token("r1")),
        };
        let kept = refreshed(
            &before,
            RefreshedTokens {
                token: token("new"),
                refresh_token: None,
            },
        );
        assert_eq!(
            (kept.token, kept.refresh_token),
            (token("new"), Some(token("r1")))
        );
        let rotated = refreshed(
            &before,
            RefreshedTokens {
                token: token("new"),
                refresh_token: Some(token("r2")),
            },
        );
        assert_eq!(rotated.refresh_token, Some(token("r2")));
    }
}
