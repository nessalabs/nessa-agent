use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Provider(pub nessa_types::agents::AgentId);

impl<'de> Deserialize<'de> for Provider {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let name = String::deserialize(deserializer)?;
        nessa_types::agents::AgentId::parse(&name)
            .map(Self)
            .ok_or_else(|| serde::de::Error::custom(format_args!("unknown agent `{name}`")))
    }
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum LoginFailure {
    UntrustedCaller,
    Unavailable,
    LaunchFailed,
    InvalidCommand,
}

pub trait ProviderLogin: Send + Sync {
    fn available(&self) -> bool;
    fn open(&self, sign_in: &super::CheckedSignIn) -> Result<(), LoginFailure>;
}
