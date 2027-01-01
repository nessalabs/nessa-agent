use super::{keep_in, Item, Refusal};
use security_framework::{
    base::Error,
    os::macos::keychain::SecKeychain,
    passwords::{delete_generic_password, get_generic_password, set_generic_password},
};
use std::sync::{PoisonError, RwLock};
use zeroize::Zeroizing;

const AUTH_FAILED: i32 = -25293;
const ITEM_NOT_FOUND: i32 = -25300;

static DIALOGS: RwLock<()> = RwLock::new(());

struct Named<'a> {
    service: &'a str,
    account: &'a str,
}

fn refusal(error: Error) -> Refusal {
    match error.code() {
        AUTH_FAILED => Refusal::AnotherBuild,
        code => Refusal::Unavailable(code),
    }
}

impl Item for Named<'_> {
    fn read(&mut self) -> Result<Option<Zeroizing<Vec<u8>>>, Refusal> {
        match get_generic_password(self.service, self.account) {
            Ok(secret) => Ok(Some(Zeroizing::new(secret))),
            Err(error) if error.code() == ITEM_NOT_FOUND => Ok(None),
            Err(error) => Err(refusal(error)),
        }
    }
    fn write(&mut self, secret: &[u8]) -> Result<(), Refusal> {
        set_generic_password(self.service, self.account, secret).map_err(refusal)
    }
    fn delete(&mut self) -> Result<(), Refusal> {
        match delete_generic_password(self.service, self.account) {
            Ok(()) => Ok(()),
            Err(error) if error.code() == ITEM_NOT_FOUND => Ok(()),
            Err(error) => Err(refusal(error)),
        }
    }
}

fn quietly<T>(run: impl FnOnce() -> Result<T, Refusal>) -> Result<T, Refusal> {
    let _turn = DIALOGS.write().unwrap_or_else(PoisonError::into_inner);
    let _silence = SecKeychain::disable_user_interaction().map_err(refusal)?;
    run()
}

pub fn with_dialogs<T>(run: impl FnOnce() -> T) -> T {
    let _turn = DIALOGS.read().unwrap_or_else(PoisonError::into_inner);
    run()
}

pub fn read(service: &str, account: &str) -> Result<Option<Zeroizing<Vec<u8>>>, Refusal> {
    quietly(|| Named { service, account }.read())
}

pub fn keep(service: &str, account: &str, secret: &[u8]) -> Result<(), Refusal> {
    quietly(|| keep_in(&mut Named { service, account }, secret))
}

pub fn forget(service: &str, account: &str) -> Result<(), Refusal> {
    quietly(|| Named { service, account }.delete())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quiet_read_switches_dialogs_back_on() {
        let account = format!("absent-{}", std::process::id());
        assert_eq!(read("so.nessa.quiet-test", &account), Ok(None));
        assert!(SecKeychain::user_interaction_allowed().unwrap());
    }
}
