use std::fmt;

/// How far an agent may drive the in-app browser.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum AgentAccess {
    /// The agent does not drive the browser.
    Off,
    /// The agent reaches the browser only through the local gateway.
    LocalGatewayOnly,
    /// The agent may drive the browser.
    On,
}

impl AgentAccess {
    /// The document spelling of this access.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::LocalGatewayOnly => "local_gateway_only",
            Self::On => "on",
        }
    }

    /// Parse the document spelling.
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "off" => Some(Self::Off),
            "local_gateway_only" => Some(Self::LocalGatewayOnly),
            "on" => Some(Self::On),
            _ => None,
        }
    }
}

impl fmt::Display for AgentAccess {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}
