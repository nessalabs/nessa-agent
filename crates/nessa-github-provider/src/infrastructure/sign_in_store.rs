use crate::application::sign_in::{Generation, SignInState, SignInStore, StoreFailed};
use fs2::FileExt;
use nessa_gateway::github::domain::{AccessToken, GithubAccount, GithubSignIn};
use nessa_gateway::secrets::KeychainSecret;
use nessa_local_storage::{create_directory, open, sync_directory, OpenMode, PrivateTempFile};
use nessa_vault::application::SecretStore;
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use zeroize::Zeroizing;

const PURPOSE: &str = "github-issue-provider";
const LOCK: &str = "sign-in.lock";
const GENERATIONS: &str = "sign-in";
const GENERATION: &str = "generation";
const GENERATION_LIMIT: u64 = 32;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Entry {
    account_id: u64,
    login: String,
    token: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    refresh_token: Option<String>,
}

pub struct KeychainSignIns {
    secret: Box<dyn SecretStore>,
    lock: PathBuf,
    generations: PathBuf,
}

struct Held(File);

impl Drop for Held {
    fn drop(&mut self) {
        let _ = FileExt::unlock(&self.0);
    }
}

impl KeychainSignIns {
    pub fn new(data: &Path) -> Result<Self, StoreFailed> {
        let secret = KeychainSecret::new(data, PURPOSE).map_err(|_| StoreFailed)?;
        Self::over(Box::new(secret), data)
    }

    pub fn over(secret: Box<dyn SecretStore>, data: &Path) -> Result<Self, StoreFailed> {
        let generations = data.join(GENERATIONS);
        create_directory(&generations).map_err(|_| StoreFailed)?;
        Ok(Self {
            secret,
            lock: data.join(LOCK),
            generations,
        })
    }

    fn hold(&self) -> Result<Held, StoreFailed> {
        let file = open(&self.lock, OpenMode::OpenOrCreate).map_err(|_| StoreFailed)?;
        file.lock_exclusive().map_err(|_| StoreFailed)?;
        Ok(Held(file))
    }

    fn generation(&self) -> Result<Generation, StoreFailed> {
        let file = match open(&self.generations.join(GENERATION), OpenMode::Read) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Generation(0)),
            Err(_) => return Err(StoreFailed),
        };
        let mut text = String::new();
        file.take(GENERATION_LIMIT)
            .read_to_string(&mut text)
            .map_err(|_| StoreFailed)?;
        text.trim().parse().map(Generation).map_err(|_| StoreFailed)
    }

    fn advance(&self, from: Generation) -> Result<(), StoreFailed> {
        let next = from.0.checked_add(1).ok_or(StoreFailed)?;
        let mut file = PrivateTempFile::new_in(&self.generations).map_err(|_| StoreFailed)?;
        file.as_file_mut()
            .write_all(next.to_string().as_bytes())
            .map_err(|_| StoreFailed)?;
        file.as_file().sync_all().map_err(|_| StoreFailed)?;
        file.persist(&self.generations.join(GENERATION))
            .map_err(|_| StoreFailed)?;
        sync_directory(&self.generations).map_err(|_| StoreFailed)
    }

    fn read(&self) -> Result<Option<GithubSignIn>, StoreFailed> {
        let Some(bytes) = self.secret.read().map_err(|_| StoreFailed)? else {
            return Ok(None);
        };
        let entry: Entry = serde_json::from_slice(&bytes).map_err(|_| StoreFailed)?;
        Ok(Some(GithubSignIn {
            account: GithubAccount {
                id: entry.account_id,
                login: entry.login,
            },
            token: AccessToken::new(entry.token).ok_or(StoreFailed)?,
            refresh_token: match entry.refresh_token {
                Some(token) => Some(AccessToken::new(token).ok_or(StoreFailed)?),
                None => None,
            },
        }))
    }

    fn write(&self, sign_in: &GithubSignIn) -> Result<(), StoreFailed> {
        let bytes = Zeroizing::new(
            serde_json::to_vec(&Entry {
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
}

impl SignInStore for KeychainSignIns {
    fn load(&self) -> Result<SignInState, StoreFailed> {
        let _held = self.hold()?;
        Ok(SignInState {
            generation: self.generation()?,
            sign_in: self.read()?,
        })
    }

    fn save(&self, expected: Generation, sign_in: &GithubSignIn) -> Result<bool, StoreFailed> {
        let _held = self.hold()?;
        if self.generation()? != expected {
            return Ok(false);
        }
        self.advance(expected)?;
        self.write(sign_in).map(|()| true)
    }

    fn refresh(
        &self,
        generation: Generation,
        expected: &GithubSignIn,
        next: &GithubSignIn,
    ) -> Result<Option<GithubSignIn>, StoreFailed> {
        let _held = self.hold()?;
        if self.generation()? != generation {
            return Ok(None);
        }
        match self.read()? {
            None => Ok(None),
            Some(stored) if &stored == expected => self.write(next).map(|()| Some(next.clone())),
            Some(stored) => Ok(Some(stored)),
        }
    }

    fn sign_out(&self) -> Result<(), StoreFailed> {
        let _held = self.hold()?;
        self.advance(self.generation()?)?;
        self.secret.delete().map_err(|_| StoreFailed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_vault::application::SecretUnavailable;
    use std::sync::Mutex;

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

    fn signed(id: u64, token: &str) -> GithubSignIn {
        GithubSignIn {
            account: GithubAccount {
                id,
                login: format!("user{id}"),
            },
            token: AccessToken::new(token.into()).unwrap(),
            refresh_token: AccessToken::new("refresh".into()),
        }
    }

    #[test]
    fn a_save_is_kept_only_under_the_generation_it_started_with() {
        let data = tempfile::tempdir().unwrap();
        let store = KeychainSignIns::over(Box::<Kept>::default(), data.path()).unwrap();
        let start = store.load().unwrap();
        assert_eq!(start.sign_in, None);
        let a = signed(7, "a");
        assert_eq!(store.save(start.generation, &a), Ok(true));
        let now = store.load().unwrap();
        assert_eq!(now.sign_in, Some(a.clone()));
        assert_ne!(now.generation, start.generation);
        assert_eq!(store.save(start.generation, &signed(8, "b")), Ok(false));
        assert_eq!(store.load().unwrap(), now);
    }

    #[test]
    fn a_sign_out_moves_the_generation_so_an_older_sign_in_never_lands() {
        let data = tempfile::tempdir().unwrap();
        let store = KeychainSignIns::over(Box::<Kept>::default(), data.path()).unwrap();
        let start = store.load().unwrap().generation;
        let b = store.load().unwrap().generation;
        assert!(store.save(b, &signed(8, "b")).unwrap());
        store.sign_out().unwrap();
        let out = store.load().unwrap();
        assert_eq!(out.sign_in, None);
        assert_eq!(store.save(start, &signed(7, "a")), Ok(false));
        assert_eq!(store.load().unwrap(), out);
    }

    #[test]
    fn a_refresh_lands_only_under_its_generation_and_keeps_a_newer_token() {
        let data = tempfile::tempdir().unwrap();
        let store = KeychainSignIns::over(Box::<Kept>::default(), data.path()).unwrap();
        let start = store.load().unwrap().generation;
        let a = signed(7, "a");
        store.save(start, &a).unwrap();
        let at = store.load().unwrap().generation;
        let renewed = signed(7, "a2");
        assert_eq!(store.refresh(at, &a, &renewed), Ok(Some(renewed.clone())));
        assert_eq!(
            store.refresh(at, &a, &signed(7, "a3")),
            Ok(Some(renewed.clone()))
        );
        assert_eq!(store.refresh(start, &renewed, &signed(7, "x")), Ok(None));
        store.sign_out().unwrap();
        assert_eq!(store.refresh(at, &renewed, &signed(7, "y")), Ok(None));
        assert_eq!(store.load().unwrap().sign_in, None);
    }

    #[test]
    fn a_damaged_entry_is_a_store_failure() {
        let data = tempfile::tempdir().unwrap();
        let kept = Kept::default();
        kept.write(b"{\"login\":1}").unwrap();
        assert_eq!(
            KeychainSignIns::over(Box::new(kept), data.path())
                .unwrap()
                .load(),
            Err(StoreFailed)
        );
    }
}
