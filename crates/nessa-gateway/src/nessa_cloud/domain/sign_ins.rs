use nessa_cloud_client::DeviceToken;

use super::CloudAccount;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CloudSignIn {
    pub token: DeviceToken,
    pub account: CloudAccount,
    pub signed_in_by: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeptSignIns {
    current: Option<CloudSignIn>,
    to_end: Vec<DeviceToken>,
}

impl KeptSignIns {
    #[must_use]
    pub fn of(current: Option<CloudSignIn>, to_end: Vec<DeviceToken>) -> Self {
        Self { current, to_end }
    }

    #[must_use]
    pub fn current(&self) -> Option<&CloudSignIn> {
        self.current.as_ref()
    }

    #[must_use]
    pub fn to_end(&self) -> &[DeviceToken] {
        &self.to_end
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.current.is_none() && self.to_end.is_empty()
    }

    #[must_use]
    pub fn takes(self, new: CloudSignIn) -> Self {
        let without = self.signs_out();
        Self {
            current: Some(new),
            ..without
        }
    }

    #[must_use]
    pub fn signs_out(mut self) -> Self {
        match self.current.take() {
            Some(old) => self.gives_back(old.token),
            None => self,
        }
    }

    #[must_use]
    pub fn goes_back_to(self, old: Option<CloudSignIn>) -> Self {
        let mut without = self.signs_out();
        if let Some(old) = &old {
            without = without.has_ended(old.token.sign_in());
        }
        Self {
            current: old,
            ..without
        }
    }

    #[must_use]
    pub fn gives_back(mut self, token: DeviceToken) -> Self {
        self.to_end.retain(|one| one.sign_in() != token.sign_in());
        self.to_end.push(token);
        self
    }

    #[must_use]
    pub fn has_ended(mut self, sign_in: &str) -> Self {
        self.to_end.retain(|one| one.sign_in() != sign_in);
        self
    }

    #[must_use]
    pub fn uses(&self, sign_in: &str) -> bool {
        self.current
            .as_ref()
            .is_some_and(|current| current.token.sign_in() == sign_in)
    }

    #[must_use]
    pub fn is_refused(mut self, sign_in: &str) -> Self {
        if self.uses(sign_in) {
            self.current = None;
        }
        self
    }

    #[must_use]
    pub fn renews(mut self, token: DeviceToken) -> Self {
        if let Some(current) = self.current.as_mut() {
            if current.token.sign_in() == token.sign_in() {
                current.token = token;
            }
        }
        self
    }
}
