use serde::{Deserialize, Serialize};

pub const PROGRAM: &str = "nessa-mcp-stand-in";
pub const IMAGE_PATH: &str = "/opt/nessa/bin/nessa-mcp-stand-in";
pub const SESSION_VARIABLE: &str = "NESSA_MCP_SESSION";
pub const MAX_HELLO_BYTES: usize = 4096;

#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Hello {
    pub server: String,
    pub configuration: String,
    pub session: String,
}

impl std::fmt::Debug for Hello {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Hello")
            .field("server", &self.server)
            .field("configuration", &self.configuration)
            .field("session", &"..")
            .finish()
    }
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub enum Answer {
    Accepted,
    Refused { reason: Refusal, message: String },
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Refusal {
    UnknownSession,
    UnknownServer,
    ConfigurationChanged,
    Unavailable,
}
