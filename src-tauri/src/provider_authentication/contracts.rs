use serde::{Deserialize, Serialize};

/// The agent to sign in, named on the wire by its agent name.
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

/// Outside-process login launch, supplied by host composition.
pub trait ProviderLogin: Send + Sync {
    /// Whether this host implements a provider login launcher.
    fn available(&self) -> bool;
    fn open(&self, sign_in: &super::CheckedSignIn) -> Result<(), LoginFailure>;
}
