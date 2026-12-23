use nessa_auth::domain::{OrganizationId, PrincipalId};
use ring::hmac;

const PURPOSE: &str = "nessa live document typing";

pub type TypingKey = [u8; 32];

pub struct TypingKeys {
    root: hmac::Key,
}

impl TypingKeys {
    pub fn new(root: &[u8]) -> Self {
        Self {
            root: hmac::Key::new(hmac::HMAC_SHA256, root),
        }
    }

    pub fn key(&self, organization: &OrganizationId, person: &PrincipalId, doc: &str) -> TypingKey {
        let mut asked = hmac::Context::with_key(&self.root);
        for part in [PURPOSE, organization.as_str(), person.as_str(), doc] {
            asked.update(&(part.len() as u64).to_be_bytes());
            asked.update(part.as_bytes());
        }
        let mut key = TypingKey::default();
        key.copy_from_slice(asked.sign().as_ref());
        key
    }
}
