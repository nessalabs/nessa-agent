use cedar_policy::{Context, Entity, RestrictedExpression};
use nessa_cedar::{entity_uid, CedarBundle};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, LazyLock};

use crate::application::{
    BrowserDecision, BrowserPolicyEvaluator, BrowserPolicyUnavailable, BrowserReview, BrowserUse,
    RulePrincipal,
};
use crate::domain::{AgentAccess, Site};

const SCHEMA: &str = include_str!("schema.json");
const POLICIES: &str = include_str!("policies.cedar");
const OWNER: &str = "Nessa::Owner";
const GRANT: &str = "Nessa::Grant";
const SITE: &str = "Nessa::Site";
const TOOL: &str = "Nessa::BrowserTool";
const ACTION: &str = "Nessa::Action";

fn loaded(schema: &str, policies: &str) -> Result<Arc<CedarBundle>, BrowserPolicyUnavailable> {
    CedarBundle::from_json_schema(schema, policies)
        .map(Arc::new)
        .map_err(|_| BrowserPolicyUnavailable)
}

static SHIPPED: LazyLock<Result<Arc<CedarBundle>, BrowserPolicyUnavailable>> =
    LazyLock::new(|| loaded(SCHEMA, POLICIES));

#[derive(Clone)]
pub struct CedarBrowserPolicyEvaluator {
    bundle: Arc<CedarBundle>,
}

impl CedarBrowserPolicyEvaluator {
    pub fn validated() -> Result<Self, BrowserPolicyUnavailable> {
        SHIPPED.clone().map(|bundle| Self { bundle })
    }

    #[cfg(feature = "own-tests")]
    #[cfg(test)]
    fn from_sources(schema: &str, policies: &str) -> Result<Self, BrowserPolicyUnavailable> {
        loaded(schema, policies).map(|bundle| Self { bundle })
    }
}

impl BrowserPolicyEvaluator for CedarBrowserPolicyEvaluator {
    fn use_browser(
        &self,
        ask: BrowserUse<'_>,
    ) -> Result<BrowserDecision, BrowserPolicyUnavailable> {
        let resource = entity(
            SITE,
            ask.site.as_str(),
            [(
                "host",
                RestrictedExpression::new_string(ask.site.as_str().to_owned()),
            )],
        )?;
        decide(
            &self.bundle,
            principal(ask.principal)?,
            "browser.use",
            resource,
            use_context(ask.agent_access, ask.gateway_local, ask.allowed_sites)?,
        )
    }

    fn skip_review(&self, ask: BrowserReview) -> Result<BrowserDecision, BrowserPolicyUnavailable> {
        let resource = entity(
            TOOL,
            ask.tool.name(),
            [(
                "name",
                RestrictedExpression::new_string(ask.tool.name().to_owned()),
            )],
        )?;
        decide(
            &self.bundle,
            principal(ask.principal)?,
            "browser.skipReview",
            resource,
            Context::from_pairs([(
                "approvalMode".to_owned(),
                RestrictedExpression::new_string(ask.mode.as_str().to_owned()),
            )])
            .map_err(|_| BrowserPolicyUnavailable)?,
        )
    }
}

fn use_context(
    access: AgentAccess,
    gateway_local: bool,
    allowed: &[Site],
) -> Result<Context, BrowserPolicyUnavailable> {
    let mut hosts: Vec<&str> = allowed.iter().map(Site::as_str).collect();
    hosts.sort_unstable();
    hosts.dedup();
    Context::from_pairs([
        (
            "agentAccess".to_owned(),
            RestrictedExpression::new_string(access.as_str().to_owned()),
        ),
        (
            "gatewayLocal".to_owned(),
            RestrictedExpression::new_bool(gateway_local),
        ),
        (
            "allowedSites".to_owned(),
            RestrictedExpression::new_set(
                hosts
                    .into_iter()
                    .map(|host| RestrictedExpression::new_string(host.to_owned()))
                    .collect::<Vec<_>>(),
            ),
        ),
    ])
    .map_err(|_| BrowserPolicyUnavailable)
}

fn decide(
    bundle: &CedarBundle,
    principal: Entity,
    action: &str,
    resource: Entity,
    context: Context,
) -> Result<BrowserDecision, BrowserPolicyUnavailable> {
    let action = entity_uid(ACTION, action).map_err(|_| BrowserPolicyUnavailable)?;
    let request = bundle
        .request(principal.uid(), action, resource.uid(), context)
        .map_err(|_| BrowserPolicyUnavailable)?;
    let entities = bundle
        .entities([principal, resource])
        .map_err(|_| BrowserPolicyUnavailable)?;
    let outcome = bundle
        .evaluate(&request, &entities)
        .map_err(|_| BrowserPolicyUnavailable)?;
    Ok(if outcome.allowed {
        BrowserDecision::Allow {
            rules: outcome.reasons,
        }
    } else {
        BrowserDecision::Refuse {
            rules: outcome.reasons,
        }
    })
}

fn principal(who: RulePrincipal) -> Result<Entity, BrowserPolicyUnavailable> {
    let (kind, id) = match who {
        RulePrincipal::Owner => (OWNER, "owner"),
        RulePrincipal::Grant => (GRANT, "grant"),
    };
    entity(kind, id, [])
}

fn entity(
    entity_type: &str,
    id: &str,
    attributes: impl IntoIterator<Item = (&'static str, RestrictedExpression)>,
) -> Result<Entity, BrowserPolicyUnavailable> {
    Entity::new(
        entity_uid(entity_type, id).map_err(|_| BrowserPolicyUnavailable)?,
        attributes
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value))
            .collect::<HashMap<_, _>>(),
        HashSet::new(),
    )
    .map_err(|_| BrowserPolicyUnavailable)
}

#[cfg(feature = "own-tests")]
#[cfg(test)]
#[path = "../../../../tests/conversation/browser_policy_table.rs"]
mod table;
