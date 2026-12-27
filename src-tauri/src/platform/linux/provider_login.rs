use crate::provider_authentication::{CheckedSignIn, LoginFailure, ProviderLogin};

pub struct LinuxProviderLogin;

impl ProviderLogin for LinuxProviderLogin {
    fn available(&self) -> bool {
        false
    }
    fn open(&self, _: &CheckedSignIn) -> Result<(), LoginFailure> {
        Err(LoginFailure::Unavailable)
    }
}

#[cfg(test)]
#[path = "../../../tests/platform/linux/provider_login.rs"]
mod tests;
