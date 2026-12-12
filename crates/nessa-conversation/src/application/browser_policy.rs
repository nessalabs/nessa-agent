//! Whether a chat may use the browser, and the stamp a send rechecks.
//!
//! `BrowserPolicyEvaluator` is the port. Cedar
//! (`infrastructure::browser_policy::cedar`) answers `browser.use` and
//! `browser.skipReview`. A remembered site rule is the permission-rule
//! catalog's settle. This module asks those and stamps the revision; it does
//! not compare an allowlist, a mode, or a tool name itself.
//!
//! ```text
//! open_browser_bridge ──▶ browser.use
//!                     ──▶ permission rule settle (a site rule, if one allows)
//!                     ──▶ browser.skipReview (otherwise)
//!                     ──▶ BrowserBridgeGrant (revision fixed)
//! recheck_browser_send ──▶ revision, then browser.use, then the basis's owner
//! ```

use nessa_sdk::application::agent_execution::permissions::{PermissionCaller, PermissionRules};
use nessa_sdk::domain::agent_execution::permissions::PermissionEffect;

use crate::domain::{
    AgentAccess, BrowserBridgeGrant, BrowserTool, ChatAccess, GrantBasis, GrantInitiator, Site,
};

use super::permission_rules::RulePrincipal;

/// What is true when the bridge asks to use a site.
#[derive(Clone, Copy, Debug)]
pub struct BrowserFacts<'a> {
    /// The chat's principal.
    pub principal: RulePrincipal,
    /// The site the bridge would open.
    pub site: &'a str,
    /// The organization's agent access.
    pub agent_access: AgentAccess,
    /// Whether this gateway is the local one.
    pub gateway_local: bool,
    /// The browser policy's site allowlist.
    pub allowed_sites: &'a [Site],
    /// The browser policy's revision.
    pub policy_revision: u64,
    /// The chat's access mode.
    pub mode: ChatAccess,
    /// Workspace a remembered rule is scoped to.
    pub workspace: &'a str,
    /// Harness a remembered rule is scoped to.
    pub source: &'a str,
}

/// Opening a grant: the facts, the tool, and who is asking.
#[derive(Clone, Copy, Debug)]
pub struct OpenBrowserBridge<'a> {
    /// The facts Cedar and the stamp see.
    pub facts: BrowserFacts<'a>,
    /// Tool name the bridge was asked to run.
    pub tool: &'a str,
    /// Who is asking. The host verified this.
    pub initiator: &'a GrantInitiator,
}

/// A send of a stamp already issued.
#[derive(Clone, Copy, Debug)]
pub struct BrowserSend<'a> {
    /// The facts as they are at send.
    pub facts: BrowserFacts<'a>,
}

/// What `browser.use` is asked.
#[derive(Clone, Copy, Debug)]
pub struct BrowserUse<'a> {
    /// The chat's principal.
    pub principal: RulePrincipal,
    /// The site.
    pub site: &'a Site,
    /// The organization's agent access.
    pub agent_access: AgentAccess,
    /// Whether this gateway is the local one.
    pub gateway_local: bool,
    /// The allowlist.
    pub allowed_sites: &'a [Site],
}

/// What `browser.skipReview` is asked.
#[derive(Clone, Copy, Debug)]
pub struct BrowserReview {
    /// The chat's principal.
    pub principal: RulePrincipal,
    /// The tool.
    pub tool: BrowserTool,
    /// The chat's access mode.
    pub mode: ChatAccess,
}

/// Cedar's answer, with the policy ids that decided it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BrowserDecision {
    /// A policy permitted it.
    Allow {
        /// The permitting policy ids, in order.
        rules: Vec<String>,
    },
    /// A policy forbade it, or none permitted it.
    Refuse {
        /// The forbidding policy ids; empty when none permitted it.
        rules: Vec<String>,
    },
}

impl BrowserDecision {
    fn rules(&self) -> &[String] {
        match self {
            Self::Allow { rules } | Self::Refuse { rules } => rules,
        }
    }
}

/// The policy could not be asked. Callers refuse the bridge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BrowserPolicyUnavailable;

/// Answers `browser.use` and `browser.skipReview`.
pub trait BrowserPolicyEvaluator: Send + Sync {
    /// Whether `ask` may use the browser on that site.
    fn use_browser(&self, ask: BrowserUse<'_>)
        -> Result<BrowserDecision, BrowserPolicyUnavailable>;

    /// Whether `ask` may run its tool without a review card.
    fn skip_review(&self, ask: BrowserReview) -> Result<BrowserDecision, BrowserPolicyUnavailable>;
}

/// Why a grant was not stamped, or a send was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BridgeRefusal {
    /// The site is not a host.
    InvalidSite,
    /// The tool is not a browser tool.
    NotABrowserTool,
    /// `browser.use` refused.
    UseRefused {
        /// The policies that refused, if any decided.
        rules: Vec<String>,
    },
    /// A remembered rule denies this site.
    DeniedByRule {
        /// The denying rule.
        rule_id: String,
    },
    /// The policy could not be asked, or the rules could not be read.
    Unavailable,
    /// The stamp's revision is not the policy's revision now.
    StaleRevision,
    /// The send names a different site than the stamp.
    OtherSite,
    /// The card is still open.
    AwaitingReview,
    /// The stamp skipped review because the chat was full access, and it is
    /// not full access now.
    ModeNoLongerFull,
    /// The remembered rule no longer allows this site.
    RuleNoLongerMatches,
}

/// Stamp a grant for `request`.
///
/// `browser.use` is asked first. A remembered allow for this site is the
/// basis when settle returns one; otherwise `browser.skipReview` decides
/// whether a read skips the card. The revision on the grant is
/// `request.facts.policy_revision` and does not move.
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

/// Recheck `grant` before it is sent.
///
/// A different policy revision is [`BridgeRefusal::StaleRevision`] and Cedar
/// is not asked. The stamp is not updated. A full-access basis asks
/// `browser.skipReview` again. A remembered basis asks settle again.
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
        GrantBasis::FullAccess => match browser
            .skip_review(BrowserReview {
                principal: send.facts.principal,
                tool: grant.tool(),
                mode: send.facts.mode,
            })
            .map_err(|_| BridgeRefusal::Unavailable)?
        {
            BrowserDecision::Allow { .. } => Ok(()),
            BrowserDecision::Refuse { .. } => Err(BridgeRefusal::ModeNoLongerFull),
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
        tool.name(),
        Some(site.as_str()),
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
        BrowserDecision::Allow { .. } => Ok(GrantBasis::FullAccess),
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
        grant.tool().name(),
        Some(site.as_str()),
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
