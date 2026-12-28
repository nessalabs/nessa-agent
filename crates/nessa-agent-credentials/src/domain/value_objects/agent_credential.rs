use std::{error::Error, fmt};

pub use nessa_types::agents::AgentCredentialKind;

pub struct AgentCredential {
    kind: AgentCredentialKind,
    secret: Box<str>,
}

impl AgentCredential {
    pub fn new(kind: AgentCredentialKind, secret: Vec<u8>) -> Result<Self, AgentCredentialError> {
        if secret.is_empty() || secret.len() > 16 * 1024 {
            return Err(AgentCredentialError);
        }
        let secret = String::from_utf8(secret).map_err(|_| AgentCredentialError)?;
        if secret.chars().all(char::is_whitespace) || secret.chars().any(char::is_control) {
            return Err(AgentCredentialError);
        }
        Ok(Self {
            kind,
            secret: secret.into_boxed_str(),
        })
    }

    pub const fn kind(&self) -> AgentCredentialKind {
        self.kind
    }

    pub fn expose(&self) -> &str {
        &self.secret
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AgentCredentialError;

impl fmt::Display for AgentCredentialError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("agent credential must be bounded nonblank plain text")
    }
}

impl Error for AgentCredentialError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credentials_accept_only_bounded_plain_utf8_text() {
        for secret in [
            Vec::new(),
            b"line\nbreak".to_vec(),
            b"   ".to_vec(),
            vec![0xff],
        ] {
            assert_eq!(
                AgentCredential::new(AgentCredentialKind::ApiKey, secret).err(),
                Some(AgentCredentialError)
            );
        }
        assert_eq!(
            AgentCredential::new(AgentCredentialKind::ApiKey, vec![b'x'; 16 * 1024 + 1]).err(),
            Some(AgentCredentialError)
        );
    }

    #[test]
    fn a_valid_credential_preserves_its_kind_and_exact_text() {
        let credential =
            AgentCredential::new(AgentCredentialKind::OAuthToken, b" token ".to_vec()).unwrap();

        assert_eq!(credential.kind(), AgentCredentialKind::OAuthToken);
        assert_eq!(credential.expose(), " token ");
    }

    #[test]
    fn a_small_secret_uses_a_bounded_slice_representation() {
        let mut secret = Vec::with_capacity(1024 * 1024);
        secret.extend_from_slice(b"key");
        let mut overallocated = String::with_capacity(1024 * 1024);
        overallocated.push_str("key");
        assert!(overallocated.capacity() > overallocated.len());

        let credential = AgentCredential::new(AgentCredentialKind::ApiKey, secret).unwrap();

        assert_eq!(credential.expose(), "key");
        assert_eq!(
            std::mem::size_of_val(&credential.secret),
            std::mem::size_of::<Box<str>>()
        );
        assert_ne!(
            std::mem::size_of_val(&credential.secret),
            std::mem::size_of_val(&overallocated)
        );
    }
}
