use std::fmt;

/// How far an agent may drive the in-app browser.
///
/// Ordered from most restrictive ([`Self::Off`]) to least restrictive ([`Self::On`]).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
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

    /// Restrictiveness rank: `0` is most restrictive (`Off`), `2` is least restrictive (`On`).
    pub const fn rank(self) -> u8 {
        match self {
            Self::Off => 0,
            Self::LocalGatewayOnly => 1,
            Self::On => 2,
        }
    }

    /// Return the more restrictive of `self` and `other`.
    ///
    /// Combining two access policies never loosens either restriction.
    pub const fn most_restrictive(self, other: Self) -> Self {
        if self.rank() <= other.rank() {
            self
        } else {
            other
        }
    }
}

impl fmt::Display for AgentAccess {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// How far the in-app browser itself may go.
///
/// This is the person's browsing mode. Agent access is a separate fact.
/// Ordered from most restrictive ([`Self::Off`]) to least restrictive ([`Self::Full`]).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum BrowserAccess {
    /// No navigation, pop-up, or download.
    Off,
    /// Allowlisted pages may open. Downloads are refused.
    ReadOnly,
    /// Allowlisted pages may open and their downloads may be saved.
    Full,
}

impl BrowserAccess {
    /// The document spelling of this mode.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::ReadOnly => "read_only",
            Self::Full => "full",
        }
    }

    /// Parse the document spelling.
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "off" => Some(Self::Off),
            "read_only" => Some(Self::ReadOnly),
            "full" => Some(Self::Full),
            _ => None,
        }
    }

    /// Restrictiveness rank: `0` is most restrictive (`Off`), `2` is least restrictive (`Full`).
    pub const fn rank(self) -> u8 {
        match self {
            Self::Off => 0,
            Self::ReadOnly => 1,
            Self::Full => 2,
        }
    }

    /// Return the more restrictive of `self` and `other`.
    ///
    /// Combining two browser access modes never loosens either restriction.
    pub const fn most_restrictive(self, other: Self) -> Self {
        if self.rank() <= other.rank() {
            self
        } else {
            other
        }
    }

    /// Whether navigation, frames, and pop-ups may open on allowlisted hosts.
    pub const fn allows_browsing(self) -> bool {
        !matches!(self, Self::Off)
    }

    /// Whether downloads may be saved from allowlisted hosts.
    pub const fn allows_downloads(self) -> bool {
        matches!(self, Self::Full)
    }
}

impl fmt::Display for BrowserAccess {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::{AgentAccess, BrowserAccess};

    #[test]
    fn agent_access_roundtrips_and_orders() {
        for mode in [
            AgentAccess::Off,
            AgentAccess::LocalGatewayOnly,
            AgentAccess::On,
        ] {
            assert_eq!(AgentAccess::parse(mode.as_str()), Some(mode));
            assert_eq!(mode.to_string(), mode.as_str());
        }
        assert_eq!(AgentAccess::parse("unknown"), None);
        assert!(AgentAccess::Off < AgentAccess::LocalGatewayOnly);
        assert!(AgentAccess::LocalGatewayOnly < AgentAccess::On);
        assert_eq!(
            AgentAccess::On.most_restrictive(AgentAccess::LocalGatewayOnly),
            AgentAccess::LocalGatewayOnly
        );
        assert_eq!(
            AgentAccess::LocalGatewayOnly.most_restrictive(AgentAccess::Off),
            AgentAccess::Off
        );
    }

    #[test]
    fn browser_access_roundtrips_and_orders() {
        for mode in [
            BrowserAccess::Off,
            BrowserAccess::ReadOnly,
            BrowserAccess::Full,
        ] {
            assert_eq!(BrowserAccess::parse(mode.as_str()), Some(mode));
            assert_eq!(mode.to_string(), mode.as_str());
        }
        assert_eq!(BrowserAccess::parse("unknown"), None);
        assert!(BrowserAccess::Off < BrowserAccess::ReadOnly);
        assert!(BrowserAccess::ReadOnly < BrowserAccess::Full);
        assert!(!BrowserAccess::Off.allows_browsing());
        assert!(!BrowserAccess::Off.allows_downloads());
        assert!(BrowserAccess::ReadOnly.allows_browsing());
        assert!(!BrowserAccess::ReadOnly.allows_downloads());
        assert!(BrowserAccess::Full.allows_browsing());
        assert!(BrowserAccess::Full.allows_downloads());
    }
}
