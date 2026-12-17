use crate::application::sign_in::{SignInStore, StoreFailed};
use nessa_gateway::github::domain::{AccessToken, GithubAccount, GithubSignIn};
use nessa_gateway::secrets::{KeychainSecret, SecretStore};
use serde::{Deserialize, Serialize};
use std::path::Path;
use zeroize::Zeroizing;

const PURPOSE: &str = "github-issue-provider";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Stored {
    account_id: u64,
    login: String,
    token: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    refresh_token: Option<String>,
}

pub struct KeychainSignIns {
    secret: Box<dyn SecretStore>,
}

impl KeychainSignIns {
    pub fn new(data: &Path) -> Result<Self, StoreFailed> {
        Ok(Self {
            secret: Box::new(KeychainSecret::new(data, PURPOSE).map_err(|_| StoreFailed)?),
        })
    }

    #[cfg(test)]
    pub(crate) fn with(secret: Box<dyn SecretStore>) -> Self {
        Self { secret }
    }
}

impl SignInStore for KeychainSignIns {
    fn load(&self) -> Result<Option<GithubSignIn>, StoreFailed> {
        let Some(bytes) = self.secret.read().map_err(|_| StoreFailed)? else {
            return Ok(None);
        };
        let stored: Stored = serde_json::from_slice(&bytes).map_err(|_| StoreFailed)?;
        Ok(Some(GithubSignIn {
            account: GithubAccount {
                id: stored.account_id,
                login: stored.login,
            },
            token: AccessToken::new(stored.token).ok_or(StoreFailed)?,
            refresh_token: match stored.refresh_token {
                Some(token) => Some(AccessToken::new(token).ok_or(StoreFailed)?),
                None => None,
            },
        }))
    }

    fn save(&self, sign_in: &GithubSignIn) -> Result<(), StoreFailed> {
        let bytes = Zeroizing::new(
            serde_json::to_vec(&Stored {
                account_id: sign_in.account.id,
                login: sign_in.account.login.clone(),
                token: sign_in.token.expose().to_owned(),
                refresh_token: sign_in
                    .refresh_token
                    .as_ref()
                    .map(|token| token.expose().to_owned()),
            })
            .map_err(|_| StoreFailed)?,
        );
        self.secret.write(&bytes).map_err(|_| StoreFailed)
    }

    fn delete(&self) -> Result<(), StoreFailed> {
        self.secret.delete().map_err(|_| StoreFailed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_gateway::secrets::SecretUnavailable;
    use std::sync::Mutex;

    #[derive(Default)]
    struct Held(Mutex<Option<Vec<u8>>>);

    impl SecretStore for Held {
        fn read(&self) -> Result<Option<Zeroizing<Vec<u8>>>, SecretUnavailable> {
            Ok(self.0.lock().unwrap().clone().map(Zeroizing::new))
        }
        fn write(&self, bytes: &[u8]) -> Result<(), SecretUnavailable> {
            *self.0.lock().unwrap() = Some(bytes.to_vec());
            Ok(())
        }
        fn delete(&self) -> Result<(), SecretUnavailable> {
            *self.0.lock().unwrap() = None;
            Ok(())
        }
    }

    #[test]
    fn a_sign_in_round_trips_with_its_refresh_token_and_is_forgotten() {
        let store = KeychainSignIns::with(Box::<Held>::default());
        assert_eq!(store.load(), Ok(None));
        let sign_in = GithubSignIn {
            account: GithubAccount {
                id: 7,
                login: "octo".into(),
            },
            token: AccessToken::new("token".into()).unwrap(),
            refresh_token: AccessToken::new("refresh".into()),
        };
        store.save(&sign_in).unwrap();
        assert_eq!(store.load().unwrap(), Some(sign_in));
        store.delete().unwrap();
        assert_eq!(store.load(), Ok(None));
    }

    #[test]
    fn a_damaged_entry_is_a_store_failure() {
        let held = Held::default();
        held.write(b"{\"login\":1}").unwrap();
        assert_eq!(
            KeychainSignIns::with(Box::new(held)).load(),
            Err(StoreFailed)
        );
    }
}
