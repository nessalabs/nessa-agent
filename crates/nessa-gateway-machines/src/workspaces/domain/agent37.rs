use super::Failure;
use nessa_vault::domain::Secret;

#[derive(Clone)]
pub struct Agent37Account {
    pub key: Secret,
    pub ssh_private: Secret,
    pub ssh_public: String,
}
impl std::fmt::Debug for Agent37Account {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Agent37Account")
            .field("ssh_public", &self.ssh_public)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Debug)]
pub struct Agent37Connection {
    pub account: Agent37Account,
    pub template: String,
}
impl Agent37Connection {
    pub fn new(
        key: String,
        ssh_private: Vec<u8>,
        ssh_public: String,
        template: String,
    ) -> Result<Self, Failure> {
        let key_ok =
            !key.is_empty() && key.len() <= 512 && key.bytes().all(|b| b.is_ascii_graphic());
        let public_ok = ssh_public.starts_with("ssh-ed25519 ")
            && ssh_public.len() <= 512
            && !ssh_public.contains(['\r', '\n']);
        if !key_ok
            || ssh_private.is_empty()
            || ssh_private.len() > 16 * 1024
            || !public_ok
            || !pinned(&template)
        {
            return Err(Failure::InvalidInput);
        }
        Ok(Self {
            account: Agent37Account {
                key: Secret::new(key.into_bytes()),
                ssh_private: Secret::new(ssh_private),
                ssh_public,
            },
            template,
        })
    }
}

fn pinned(template: &str) -> bool {
    template.len() <= 128
        && template.matches('@').count() == 1
        && template
            .split_once('@')
            .is_some_and(|(name, pin)| !name.is_empty() && !pin.is_empty())
        && template
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.@".contains(&b))
}
