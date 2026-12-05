use std::fmt;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SandboxIdError {
    NotAConversation,
    NotASandbox,
    GenerationZero,
    GenerationExhausted,
    NotANonce,
    NotARun,
    NotAHost,
    NotAnEnvName,
}

impl fmt::Display for SandboxIdError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::NotAConversation => {
                "a sandbox is named by a lowercase hyphenated conversation UUID"
            }
            Self::NotASandbox => "a sandbox id is sbx- and a conversation UUID",
            Self::GenerationZero => "a generation starts at 1",
            Self::GenerationExhausted => "a generation has at most 12 digits",
            Self::NotANonce => "an instance nonce is 32 lowercase hex digits",
            Self::NotARun => "a run id is a lowercase hyphenated lease UUID",
            Self::NotAHost => "a host is a DNS name of at most 253 bytes, optionally starting *.",
            Self::NotAnEnvName => {
                "an environment name is uppercase letters, digits and underscores"
            }
        })
    }
}

impl std::error::Error for SandboxIdError {}
