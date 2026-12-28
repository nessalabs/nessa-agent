use crate::provider_authentication::{CheckedSignIn, LoginFailure, ProviderLogin};

pub struct OtherProviderLogin;

impl ProviderLogin for OtherProviderLogin {
    fn available(&self) -> bool {
        false
    }
    fn open(&self, _: &CheckedSignIn) -> Result<(), LoginFailure> {
        Err(LoginFailure::Unavailable)
    }
}

#[cfg(test)]
#[path = "../../../tests/platform/other/provider_login.rs"]
mod tests;
