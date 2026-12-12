//! The stamp a browser grant carries until it is sent.

use super::Site;

/// Whether the organization lets agents use the browser.
///
/// The spelling is the fact `browser.use` reads. What it allows is that
/// policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AgentAccess {
    /// The browser is off.
    Off,
    /// The browser is on only for the local gateway.
    LocalGatewayOnly,
    /// The browser is on.
    On,
}

impl AgentAccess {
    /// The spelling `browser.use` reads.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::LocalGatewayOnly => "local",
            Self::On => "on",
        }
    }

    /// The access `as_str` wrote, or `None` for any other text.
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "off" => Some(Self::Off),
            "local" => Some(Self::LocalGatewayOnly),
            "on" => Some(Self::On),
            _ => None,
        }
    }
}

/// How the person reaches the browser in this chat.
///
/// The spellings are the chat's access mode. What each spelling allows is
/// `browser.skipReview`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ChatAccess {
    /// The person is asked.
    Ask,
    /// The provider reviews; the person is still asked for the browser.
    Auto,
    /// Reads may proceed; navigate and act are still asked.
    Full,
}

impl ChatAccess {
    /// The spelling `browser.skipReview` reads.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ask => "ask",
            Self::Auto => "auto",
            Self::Full => "full",
        }
    }
}

/// A browser tool the bridge can be asked to run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BrowserTool {
    /// List the open tabs.
    Tabs,
    /// Read the page.
    Read,
    /// Capture the page.
    Screenshot,
    /// Go to a page.
    Navigate,
    /// Act on the page.
    Act,
}

impl BrowserTool {
    /// Every tool the bridge names, in a fixed order.
    pub const ALL: [Self; 5] = [
        Self::Tabs,
        Self::Read,
        Self::Screenshot,
        Self::Navigate,
        Self::Act,
    ];

    /// The tool `name` spells, or `None` when the bridge has no such tool.
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|tool| tool.name() == name)
    }

    /// The tool name the policies and the rule store match.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Tabs => "browser_tabs",
            Self::Read => "browser_read",
            Self::Screenshot => "browser_screenshot",
            Self::Navigate => "browser_navigate",
            Self::Act => "browser_act",
        }
    }
}

/// Who stamped the grant. The host verified these identities.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GrantInitiator {
    principal_id: String,
    surface_id: String,
    request_id: String,
}

impl GrantInitiator {
    /// The longest identity this stamp stores, in bytes. The same bound as a
    /// permission-rule grantor.
    pub const MAX_BYTES: usize = 256;

    /// `principal`, `surface`, and `request` when each is non-blank and within
    /// [`Self::MAX_BYTES`].
    pub fn new(principal: &str, surface: &str, request: &str) -> Option<Self> {
        Some(Self {
            principal_id: kept(principal)?,
            surface_id: kept(surface)?,
            request_id: kept(request)?,
        })
    }

    /// The principal the host verified.
    pub fn principal_id(&self) -> &str {
        &self.principal_id
    }

    /// The surface the host verified.
    pub fn surface_id(&self) -> &str {
        &self.surface_id
    }

    /// The request the host verified.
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

/// Why the stamp was issued, and why a later send is or is not a review.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GrantBasis {
    /// A card is open. The person has not answered.
    Review,
    /// The person allowed this card.
    Explicit,
    /// `browser.skipReview` allowed a read because the chat was full access.
    FullAccess,
    /// A remembered rule for this site allowed the read.
    Remembered {
        /// The rule that allowed it.
        rule_id: String,
        /// Workspace the rule is scoped to.
        workspace: String,
        /// Harness the rule is scoped to.
        source: String,
    },
}

/// The record the stamp was issued with. A later refusal does not replace it.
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
    /// The site the stamp was issued for.
    pub fn site(&self) -> &str {
        &self.site
    }

    /// The tool the stamp was issued for.
    pub fn tool(&self) -> &str {
        self.tool
    }

    /// The policy revision the stamp was issued at.
    pub fn policy_revision(&self) -> u64 {
        self.policy_revision
    }

    /// The basis at issue. An answer does not replace it.
    pub fn issued(&self) -> &GrantBasis {
        &self.issued
    }

    /// The basis now.
    pub fn basis(&self) -> &GrantBasis {
        &self.basis
    }

    /// Who stamped it.
    pub fn principal_id(&self) -> &str {
        &self.principal_id
    }

    /// The surface it was stamped from.
    pub fn surface_id(&self) -> &str {
        &self.surface_id
    }

    /// The request it was stamped for.
    pub fn request_id(&self) -> &str {
        &self.request_id
    }

    /// The `browser.use` policies that allowed the stamp, in order.
    pub fn use_rules(&self) -> &[String] {
        &self.use_rules
    }
}

/// One stamped browser grant.
///
/// The revision is the policy revision at issue. Nothing on this value
/// replaces it.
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

    /// The site this stamp is for.
    pub fn site(&self) -> &Site {
        &self.site
    }

    /// The tool this stamp is for.
    pub fn tool(&self) -> BrowserTool {
        self.tool
    }

    /// The policy revision at issue.
    pub fn policy_revision(&self) -> u64 {
        self.policy_revision
    }

    /// The basis at issue.
    pub fn issued(&self) -> &GrantBasis {
        &self.issued
    }

    /// The basis now.
    pub fn basis(&self) -> &GrantBasis {
        &self.basis
    }

    /// The stamp's record. Cloning the grant and refusing a send both leave
    /// this equal to the record at issue, apart from an answer's basis.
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

    /// The person's allow on an open card. The revision and the issued basis
    /// stay. Any other basis is [`AnswerRefusal::NotReviewing`].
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

/// Why a card could not be answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnswerRefusal {
    /// The stamp is not an open review.
    NotReviewing,
}
