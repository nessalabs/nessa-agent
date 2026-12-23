use nessa_gateway::github::domain::{AccessToken, GithubAccount, GithubSignIn};
use nessa_github_provider::application::sign_in::{
    Generation, SignInState, SignInStore, StoreFailed,
};
use nessa_github_provider::infrastructure::sign_in_store::KeychainSignIns;
use nessa_vault::application::{SecretStore, SecretUnavailable};
use std::sync::{Arc, Mutex};
use tempfile::TempDir;
use zeroize::Zeroizing;

#[derive(Default)]
struct Kept(Mutex<Option<Vec<u8>>>);

impl SecretStore for Kept {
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

pub struct SignIns {
    store: KeychainSignIns,
    _data: TempDir,
}

impl SignIns {
    pub fn signed_out() -> Arc<Self> {
        let data = tempfile::tempdir().unwrap();
        Arc::new(Self {
            store: KeychainSignIns::over(Box::<Kept>::default(), data.path()).unwrap(),
            _data: data,
        })
    }

    pub fn signed_in_as(as_who: &GithubSignIn) -> Arc<Self> {
        let store = Self::signed_out();
        store.sign_in(as_who);
        store
    }

    pub fn sign_in(&self, as_who: &GithubSignIn) {
        let generation = self.load().unwrap().generation;
        assert!(self.save(generation, as_who).unwrap());
    }

    pub fn current(&self) -> Option<GithubSignIn> {
        self.load().unwrap().sign_in
    }
}

impl SignInStore for SignIns {
    fn load(&self) -> Result<SignInState, StoreFailed> {
        self.store.load()
    }
    fn save(&self, expected: Generation, sign_in: &GithubSignIn) -> Result<bool, StoreFailed> {
        self.store.save(expected, sign_in)
    }
    fn refresh(
        &self,
        generation: Generation,
        expected: &GithubSignIn,
        next: &GithubSignIn,
    ) -> Result<Option<GithubSignIn>, StoreFailed> {
        self.store.refresh(generation, expected, next)
    }
    fn sign_out(&self) -> Result<(), StoreFailed> {
        self.store.sign_out()
    }
}

pub fn account(id: u64, token: &str, refresh: Option<&str>) -> GithubSignIn {
    GithubSignIn {
        account: GithubAccount {
            id,
            login: format!("user{id}"),
        },
        token: AccessToken::new(token.into()).unwrap(),
        refresh_token: refresh.map(|refresh| AccessToken::new(refresh.into()).unwrap()),
    }
}
