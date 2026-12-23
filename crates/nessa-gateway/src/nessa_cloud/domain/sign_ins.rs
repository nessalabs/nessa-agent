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
    pub fn is_of(&self, account: &str) -> bool {
        self.current
            .as_ref()
            .is_some_and(|current| current.token.account() == account)
    }

    fn keeps(&self, sign_in: &str) -> bool {
        self.uses(sign_in) || self.to_end.iter().any(|one| one.sign_in() == sign_in)
    }

    #[must_use]
    pub fn arrives(mut self, token: DeviceToken) -> Self {
        if self.keeps(token.sign_in()) {
            return self;
        }
        if !self.is_of(token.account()) {
            return self.lists_to_end(token);
        }
        if let Some(current) = self.current.as_mut() {
            current.token = token;
        }
        self
    }

    #[must_use]
    pub fn takes(self, new: CloudSignIn) -> Self {
        let id = new.token.sign_in();
        let has_arrived = self.to_end.iter().any(|one| one.sign_in() == id);
        if !has_arrived && !self.uses(id) {
            return self;
        }
        let without = if has_arrived {
            self.signs_out().has_ended(id)
        } else {
            self
        };
        Self {
            current: Some(new),
            ..without
        }
    }

    #[must_use]
    pub fn signs_out(mut self) -> Self {
        match self.current.take() {
            Some(old) => self.lists_to_end(old.token),
            None => self,
        }
    }

    fn lists_to_end(mut self, token: DeviceToken) -> Self {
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
    pub fn knows(self, news: &News) -> Self {
        match news {
            News::Arrived(token) => self.arrives(token.clone()),
            News::IsOver(sign_in) => self.is_refused(sign_in),
        }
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum News {
    Arrived(DeviceToken),
    IsOver(String),
}
