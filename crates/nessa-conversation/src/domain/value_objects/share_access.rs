#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Capability {
    Read,
    Comment,
    Drive,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Capabilities {
    comment: bool,
    drive: bool,
}

impl Capabilities {
    pub const fn read() -> Self {
        Self {
            comment: false,
            drive: false,
        }
    }

    pub const fn comment() -> Self {
        Self {
            comment: true,
            drive: false,
        }
    }

    pub const fn drive() -> Self {
        Self {
            comment: true,
            drive: true,
        }
    }

    pub const fn contains(self, capability: Capability) -> bool {
        match capability {
            Capability::Read => true,
            Capability::Comment => self.comment,
            Capability::Drive => self.drive,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match (self.comment, self.drive) {
            (false, false) => "read",
            (true, false) => "read+comment",
            (_, true) => "read+comment+drive",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "read" => Some(Self::read()),
            "read+comment" => Some(Self::comment()),
            "read+comment+drive" => Some(Self::drive()),
            _ => None,
        }
    }

    pub fn from_names<'a>(
        names: impl IntoIterator<Item = &'a str>,
    ) -> Result<Self, ShareAccessError> {
        let mut read = false;
        let mut comment = false;
        let mut drive = false;
        for name in names {
            match name {
                "read" if !read => read = true,
                "comment" if !comment => comment = true,
                "drive" if !drive => drive = true,
                _ => return Err(ShareAccessError::Capabilities),
            }
        }
        match (read, comment, drive) {
            (true, false, false) => Ok(Self::read()),
            (true, true, false) => Ok(Self::comment()),
            (true, true, true) => Ok(Self::drive()),
            _ => Err(ShareAccessError::Capabilities),
        }
    }

    pub fn names(self) -> impl Iterator<Item = &'static str> {
        [
            Some("read"),
            self.comment.then_some("comment"),
            self.drive.then_some("drive"),
        ]
        .into_iter()
        .flatten()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ToolPreset {
    ReadOnlyTools,
    NoShell,
    AskEverything,
    All,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolRules {
    allow: Vec<String>,
    deny: Vec<String>,
}

impl ToolRules {
    pub const MAX_RULES: usize = 16;
    pub const MAX_RULE_BYTES: usize = 48;

    pub fn new(allow: Vec<String>, deny: Vec<String>) -> Result<Self, ToolPolicyError> {
        if allow.is_empty() && deny.is_empty() {
            return Err(ToolPolicyError::NoRules);
        }
        if allow.len() > Self::MAX_RULES || deny.len() > Self::MAX_RULES {
            return Err(ToolPolicyError::TooManyRules);
        }
        for rule in allow.iter().chain(&deny) {
            if rule.is_empty() || rule.trim() != rule || rule.chars().any(char::is_control) {
                return Err(ToolPolicyError::MalformedRule);
            }
            if rule.len() > Self::MAX_RULE_BYTES {
                return Err(ToolPolicyError::RuleTooLong);
            }
        }
        Ok(Self { allow, deny })
    }

    pub fn allow(&self) -> &[String] {
        &self.allow
    }

    pub fn deny(&self) -> &[String] {
        &self.deny
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ToolChoice {
    Preset(ToolPreset),
    Rules(ToolRules),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolPolicy {
    tools: ToolChoice,
}

impl ToolPolicy {
    pub const fn preset(preset: ToolPreset) -> Self {
        Self {
            tools: ToolChoice::Preset(preset),
        }
    }

    pub fn rules(rules: ToolRules) -> Self {
        Self {
            tools: ToolChoice::Rules(rules),
        }
    }

    pub fn tools(&self) -> &ToolChoice {
        &self.tools
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolPolicyError {
    NoRules,
    TooManyRules,
    RuleTooLong,
    MalformedRule,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShareAccess {
    capabilities: Capabilities,
    policy: Option<ToolPolicy>,
}

impl ShareAccess {
    pub fn new(
        capabilities: Capabilities,
        policy: Option<ToolPolicy>,
    ) -> Result<Self, ShareAccessError> {
        match (capabilities.contains(Capability::Drive), &policy) {
            (true, None) => Err(ShareAccessError::PolicyRequired),
            (false, Some(_)) => Err(ShareAccessError::PolicyNotAllowed),
            _ => Ok(Self {
                capabilities,
                policy,
            }),
        }
    }

    pub fn read() -> Self {
        Self {
            capabilities: Capabilities::read(),
            policy: None,
        }
    }

    pub fn capabilities(&self) -> Capabilities {
        self.capabilities
    }

    pub fn policy(&self) -> Option<&ToolPolicy> {
        self.policy.as_ref()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShareAccessError {
    Capabilities,
    PolicyRequired,
    PolicyNotAllowed,
}

#[cfg(test)]
#[path = "../../../tests/conversation/share_access.rs"]
mod tests;
