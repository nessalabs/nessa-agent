use nessa_agent_domain::agent_execution::permissions::{PermissionEffect, RuleSubject};
use nessa_agent_ports::agent_execution::permissions::{PermissionCaller, PermissionRules};

use crate::domain::{
    AgentAccess, BrowserBridgeGrant, BrowserTool, ChatAccess, GrantBasis, GrantInitiator, Site,
};

use super::permission_rules::RulePrincipal;

#[derive(Clone, Copy, Debug)]
pub struct BrowserFacts<'a> {
    pub principal: RulePrincipal,
    pub site: &'a str,
    pub agent_access: AgentAccess,
    pub gateway_local: bool,
    pub allowed_sites: &'a [Site],
    pub policy_revision: u64,
    pub mode: ChatAccess,
    pub workspace: &'a str,
    pub source: &'a str,
}

#[derive(Clone, Copy, Debug)]
pub struct OpenBrowserBridge<'a> {
    pub facts: BrowserFacts<'a>,
    pub tool: &'a str,
    pub initiator: &'a GrantInitiator,
}

#[derive(Clone, Copy, Debug)]
pub struct BrowserSend<'a> {
    pub facts: BrowserFacts<'a>,
}

#[derive(Clone, Copy, Debug)]
pub struct BrowserUse<'a> {
    pub principal: RulePrincipal,
    pub site: &'a Site,
    pub agent_access: AgentAccess,
    pub gateway_local: bool,
    pub allowed_sites: &'a [Site],
}

#[derive(Clone, Copy, Debug)]
pub struct BrowserReview {
    pub principal: RulePrincipal,
    pub tool: BrowserTool,
    pub mode: ChatAccess,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BrowserDecision {
    Allow { rules: Vec<String> },
    Refuse { rules: Vec<String> },
}

impl BrowserDecision {
    fn rules(&self) -> &[String] {
        match self {
            Self::Allow { rules } | Self::Refuse { rules } => rules,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BrowserPolicyUnavailable;

pub trait BrowserPolicyEvaluator: Send + Sync {
    fn use_browser(&self, ask: BrowserUse<'_>)
        -> Result<BrowserDecision, BrowserPolicyUnavailable>;

    fn skip_review(&self, ask: BrowserReview) -> Result<BrowserDecision, BrowserPolicyUnavailable>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BridgeRefusal {
    InvalidSite,
    NotABrowserTool,
    UseRefused { rules: Vec<String> },
    DeniedByRule { rule_id: String },
    Unavailable,
    StaleRevision,
    OtherSite,
    AwaitingReview,
    ModeChanged,
    RuleNoLongerMatches,
}

impl BridgeRefusal {
    pub fn rules(&self) -> Vec<String> {
        match self {
            Self::UseRefused { rules } => rules.clone(),
            Self::DeniedByRule { rule_id } => vec![rule_id.clone()],
            _ => Vec::new(),
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            Self::AwaitingReview => "awaiting_review",
            Self::DeniedByRule { .. } | Self::UseRefused { .. } => "host_denied",
            Self::StaleRevision => "stale_revision",
            Self::OtherSite => "site_changed",
            Self::ModeChanged => "mode_changed",
            Self::RuleNoLongerMatches => "rule_revoked",
            Self::Unavailable => "browser_unavailable",
            Self::InvalidSite => "invalid_site",
            Self::NotABrowserTool => "invalid_request",
        }
    }
}

#[must_use = "a refusal stamps nothing"]
pub fn open_browser_bridge(
    browser: &dyn BrowserPolicyEvaluator,
    rules: &dyn PermissionRules,
    request: OpenBrowserBridge<'_>,
) -> Result<BrowserBridgeGrant, BridgeRefusal> {
    let site = Site::parse(request.facts.site).ok_or(BridgeRefusal::InvalidSite)?;
    let tool = BrowserTool::parse(request.tool).ok_or(BridgeRefusal::NotABrowserTool)?;
    let decision = browser
        .use_browser(BrowserUse {
            principal: request.facts.principal,
            site: &site,
            agent_access: request.facts.agent_access,
            gateway_local: request.facts.gateway_local,
            allowed_sites: request.facts.allowed_sites,
        })
        .map_err(|_| BridgeRefusal::Unavailable)?;
    let BrowserDecision::Allow { rules: use_rules } = decision else {
        return Err(BridgeRefusal::UseRefused {
            rules: decision.rules().to_vec(),
        });
    };
    let basis = basis_for(browser, rules, &request, tool, &site)?;
    Ok(BrowserBridgeGrant::stamped(
        site,
        tool,
        request.facts.policy_revision,
        basis,
        request.initiator.clone(),
        use_rules,
    ))
}

#[must_use = "a refusal still holds the stamp"]
pub fn recheck_browser_send(
    grant: &BrowserBridgeGrant,
    browser: &dyn BrowserPolicyEvaluator,
    rules: &dyn PermissionRules,
    send: BrowserSend<'_>,
) -> Result<(), BridgeRefusal> {
    if send.facts.policy_revision != grant.policy_revision() {
        return Err(BridgeRefusal::StaleRevision);
    }
    let site = Site::parse(send.facts.site).ok_or(BridgeRefusal::InvalidSite)?;
    if &site != grant.site() {
        return Err(BridgeRefusal::OtherSite);
    }
    let decision = browser
        .use_browser(BrowserUse {
            principal: send.facts.principal,
            site: &site,
            agent_access: send.facts.agent_access,
            gateway_local: send.facts.gateway_local,
            allowed_sites: send.facts.allowed_sites,
        })
        .map_err(|_| BridgeRefusal::Unavailable)?;
    if let BrowserDecision::Refuse { rules } = decision {
        return Err(BridgeRefusal::UseRefused { rules });
    }
    match grant.basis() {
        GrantBasis::Review => Err(BridgeRefusal::AwaitingReview),
        GrantBasis::Explicit => Ok(()),
        GrantBasis::AccessLevel => match browser
            .skip_review(BrowserReview {
                principal: send.facts.principal,
                tool: grant.tool(),
                mode: send.facts.mode,
            })
            .map_err(|_| BridgeRefusal::Unavailable)?
        {
            BrowserDecision::Allow { .. } => Ok(()),
            BrowserDecision::Refuse { .. } => Err(BridgeRefusal::ModeChanged),
        },
        GrantBasis::Remembered {
            rule_id,
            workspace,
            source,
        } => remembered_still(
            rules,
            send.facts.principal,
            workspace,
            source,
            grant,
            &site,
            rule_id,
        ),
    }
}

fn basis_for(
    browser: &dyn BrowserPolicyEvaluator,
    rules: &dyn PermissionRules,
    request: &OpenBrowserBridge<'_>,
    tool: BrowserTool,
    site: &Site,
) -> Result<GrantBasis, BridgeRefusal> {
    if let Some(settled) = rules.settle(
        caller(request.facts.principal),
        request.facts.workspace,
        request.facts.source,
        RuleSubject::Site {
            tool: tool.rule_tool(),
            site: site.as_str(),
        },
    ) {
        return match settled.effect() {
            PermissionEffect::Deny => Err(BridgeRefusal::DeniedByRule {
                rule_id: settled.reference().rule_id().to_owned(),
            }),
            PermissionEffect::Allow => Ok(GrantBasis::Remembered {
                rule_id: settled.reference().rule_id().to_owned(),
                workspace: request.facts.workspace.to_owned(),
                source: request.facts.source.to_owned(),
            }),
        };
    }
    match browser
        .skip_review(BrowserReview {
            principal: request.facts.principal,
            tool,
            mode: request.facts.mode,
        })
        .map_err(|_| BridgeRefusal::Unavailable)?
    {
        BrowserDecision::Allow { .. } => Ok(GrantBasis::AccessLevel),
        BrowserDecision::Refuse { .. } => Ok(GrantBasis::Review),
    }
}

fn remembered_still(
    rules: &dyn PermissionRules,
    principal: RulePrincipal,
    workspace: &str,
    source: &str,
    grant: &BrowserBridgeGrant,
    site: &Site,
    rule_id: &str,
) -> Result<(), BridgeRefusal> {
    match rules.settle(
        caller(principal),
        workspace,
        source,
        RuleSubject::Site {
            tool: grant.tool().rule_tool(),
            site: site.as_str(),
        },
    ) {
        Some(settled)
            if settled.effect() == PermissionEffect::Allow
                && settled.reference().rule_id() == rule_id =>
        {
            Ok(())
        }
        _ => Err(BridgeRefusal::RuleNoLongerMatches),
    }
}

fn caller(principal: RulePrincipal) -> PermissionCaller {
    match principal {
        RulePrincipal::Owner => PermissionCaller::Owner,
        RulePrincipal::Grant => PermissionCaller::Grant,
    }
}

#[cfg(test)]
#[path = "../../tests/conversation/browser_bridge_grant.rs"]
mod grant_tests;
