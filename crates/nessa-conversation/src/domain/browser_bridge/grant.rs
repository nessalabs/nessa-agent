use super::Site;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AgentAccess {
    Off,
    LocalGatewayOnly,
    On,
}

impl AgentAccess {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::LocalGatewayOnly => "local",
            Self::On => "on",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "off" => Some(Self::Off),
            "local" => Some(Self::LocalGatewayOnly),
            "on" => Some(Self::On),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ChatAccess {
    Ask,
    Auto,
    Full,
}

impl ChatAccess {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ask => "ask",
            Self::Auto => "auto",
            Self::Full => "full",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BrowserTool {
    Tabs,
    Read,
    Screenshot,
    Navigate,
    Act,
}

impl BrowserTool {
    pub const ALL: [Self; 5] = [
        Self::Tabs,
        Self::Read,
        Self::Screenshot,
        Self::Navigate,
        Self::Act,
    ];

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|tool| tool.name() == name)
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Tabs => "browser_tabs",
            Self::Read => "browser_read",
            Self::Screenshot => "browser_screenshot",
            Self::Navigate => "browser_navigate",
            Self::Act => "browser_act",
        }
    }

    /// The tool a remembered rule is stored and settled under. "Always
    /// allow reading this site" is one rule: the three reads settle under
    /// `browser_read`, so the tab list, the text and a picture of that site
    /// follow the same row. Navigate and act keep their own names, which
    /// `rule.grant` refuses to remember.
    pub const fn rule_tool(self) -> &'static str {
        match self {
            Self::Tabs | Self::Read | Self::Screenshot => Self::Read.name(),
            Self::Navigate | Self::Act => self.name(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GrantInitiator {
    principal_id: String,
    surface_id: String,
    request_id: String,
}

impl GrantInitiator {
    pub const MAX_BYTES: usize = 256;

    pub fn new(principal: &str, surface: &str, request: &str) -> Option<Self> {
        Some(Self {
            principal_id: kept(principal)?,
            surface_id: kept(surface)?,
            request_id: kept(request)?,
        })
    }

    pub fn principal_id(&self) -> &str {
        &self.principal_id
    }

    pub fn surface_id(&self) -> &str {
        &self.surface_id
    }

    pub fn request_id(&self) -> &str {
        &self.request_id
    }
}

fn kept(text: &str) -> Option<String> {
    if text.trim().is_empty() || text.len() > GrantInitiator::MAX_BYTES {
        return None;
    }
    Some(text.to_owned())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GrantBasis {
    Review,
    Explicit,
    FullAccess,
    Remembered {
        rule_id: String,
        workspace: String,
        source: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrowserBridgeRecord {
    site: String,
    tool: &'static str,
    policy_revision: u64,
    issued: GrantBasis,
    basis: GrantBasis,
    principal_id: String,
    surface_id: String,
    request_id: String,
    use_rules: Vec<String>,
}

impl BrowserBridgeRecord {
    pub fn site(&self) -> &str {
        &self.site
    }

    pub fn tool(&self) -> &str {
        self.tool
    }

    pub fn policy_revision(&self) -> u64 {
        self.policy_revision
    }

    pub fn issued(&self) -> &GrantBasis {
        &self.issued
    }

    pub fn basis(&self) -> &GrantBasis {
        &self.basis
    }

    pub fn principal_id(&self) -> &str {
        &self.principal_id
    }

    pub fn surface_id(&self) -> &str {
        &self.surface_id
    }

    pub fn request_id(&self) -> &str {
        &self.request_id
    }

    pub fn use_rules(&self) -> &[String] {
        &self.use_rules
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrowserBridgeGrant {
    site: Site,
    tool: BrowserTool,
    policy_revision: u64,
    issued: GrantBasis,
    basis: GrantBasis,
    initiator: GrantInitiator,
    use_rules: Vec<String>,
}

impl BrowserBridgeGrant {
    pub(crate) fn stamped(
        site: Site,
        tool: BrowserTool,
        policy_revision: u64,
        basis: GrantBasis,
        initiator: GrantInitiator,
        use_rules: Vec<String>,
    ) -> Self {
        Self {
            site,
            tool,
            policy_revision,
            issued: basis.clone(),
            basis,
            initiator,
            use_rules,
        }
    }

    pub fn site(&self) -> &Site {
        &self.site
    }

    pub fn tool(&self) -> BrowserTool {
        self.tool
    }

    pub fn policy_revision(&self) -> u64 {
        self.policy_revision
    }

    pub fn issued(&self) -> &GrantBasis {
        &self.issued
    }

    pub fn basis(&self) -> &GrantBasis {
        &self.basis
    }

    pub fn record(&self) -> BrowserBridgeRecord {
        BrowserBridgeRecord {
            site: self.site.as_str().to_owned(),
            tool: self.tool.name(),
            policy_revision: self.policy_revision,
            issued: self.issued.clone(),
            basis: self.basis.clone(),
            principal_id: self.initiator.principal_id.clone(),
            surface_id: self.initiator.surface_id.clone(),
            request_id: self.initiator.request_id.clone(),
            use_rules: self.use_rules.clone(),
        }
    }

    #[must_use = "the answered stamp is a new value"]
    pub fn answer(self) -> Result<Self, AnswerRefusal> {
        if !matches!(self.basis, GrantBasis::Review) {
            return Err(AnswerRefusal::NotReviewing);
        }
        Ok(Self {
            basis: GrantBasis::Explicit,
            ..self
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnswerRefusal {
    NotReviewing,
}
