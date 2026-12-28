use nessa_auth_ports::{domain::OrganizationId, domain::PrincipalId};
use ring::hmac;

const PURPOSE: &str = "nessa live documents on a person's computer";

pub type PersonKey = [u8; 32];

pub struct PersonKeys {
    root: hmac::Key,
}

impl PersonKeys {
    pub fn new(root: &[u8]) -> Self {
        Self {
            root: hmac::Key::new(hmac::HMAC_SHA256, root),
        }
    }

    pub fn key(&self, organization: &OrganizationId, person: &PrincipalId) -> PersonKey {
        let mut asked = hmac::Context::with_key(&self.root);
        for part in [PURPOSE, organization.as_str(), person.as_str()] {
            asked.update(&(part.len() as u64).to_be_bytes());
            asked.update(part.as_bytes());
        }
        let mut key = PersonKey::default();
        key.copy_from_slice(asked.sign().as_ref());
        key
    }
}
