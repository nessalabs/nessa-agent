use crate::application::sign_in::{Generation, SignInState, SignInStore, StoreFailed};
use nessa_gateway::github::domain::{AccessToken, GithubAccount, GithubSignIn};

pub const HANDED_TOKEN: &str = "NESSA_PROVIDER_GITHUB_TOKEN";
pub const HANDED_ACCOUNT: &str = "NESSA_PROVIDER_GITHUB_ACCOUNT";
pub const HANDED_LOGIN: &str = "NESSA_PROVIDER_GITHUB_LOGIN";

pub struct HandedSignIn(GithubSignIn);

impl HandedSignIn {
    pub fn new(token: String, account: &str, login: String) -> Option<Self> {
        let id = account.parse::<u64>().ok().filter(|id| *id > 0)?;
        if login.is_empty() || login.chars().any(char::is_control) {
            return None;
        }
        Some(Self(GithubSignIn {
            account: GithubAccount { id, login },
            token: AccessToken::new(token)?,
            refresh_token: None,
        }))
    }
}

impl SignInStore for HandedSignIn {
    fn load(&self) -> Result<SignInState, StoreFailed> {
        Ok(SignInState {
            generation: Generation(0),
            sign_in: Some(self.0.clone()),
        })
    }

    fn save(&self, _: Generation, _: &GithubSignIn) -> Result<bool, StoreFailed> {
        Ok(false)
    }

    fn refresh(
        &self,
        _: Generation,
        _: &GithubSignIn,
        _: &GithubSignIn,
    ) -> Result<Option<GithubSignIn>, StoreFailed> {
        Ok(None)
    }

    fn sign_out(&self) -> Result<(), StoreFailed> {
        Err(StoreFailed)
    }
}

#[cfg(test)]
#[path = "../../tests/infrastructure/handed_sign_in.rs"]
mod tests;
