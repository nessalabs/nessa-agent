//! Ask Cedar `browser.use` and `browser.skipReview`.

use cedar_policy::{
    Authorizer, Context, Decision, Entities, Entity, EntityId, EntityTypeName, EntityUid, PolicyId,
    PolicySet, Request, RestrictedExpression, Schema, ValidationMode, Validator,
};
use std::collections::{HashMap, HashSet};
use std::str::FromStr;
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

struct Bundle {
    schema: Schema,
    policies: PolicySet,
}

fn load(schema: &str, policies: &str) -> Result<Bundle, BrowserPolicyUnavailable> {
    let schema = Schema::from_json_str(schema).map_err(|_| BrowserPolicyUnavailable)?;
    let parsed = PolicySet::from_str(policies).map_err(|_| BrowserPolicyUnavailable)?;
    let mut policies = PolicySet::new();
    for policy in parsed.policies() {
        let id = policy
            .annotation("id")
            .ok_or(BrowserPolicyUnavailable)?
            .to_owned();
        policies
            .add(policy.new_id(PolicyId::new(&id)))
            .map_err(|_| BrowserPolicyUnavailable)?;
    }
    let bundle = Bundle { schema, policies };
    validate(&bundle)?;
    Ok(bundle)
}

fn validate(bundle: &Bundle) -> Result<(), BrowserPolicyUnavailable> {
    let validation =
        Validator::new(bundle.schema.clone()).validate(&bundle.policies, ValidationMode::Strict);
    if validation.validation_passed_without_warnings() {
        Ok(())
    } else {
        Err(BrowserPolicyUnavailable)
    }
}

fn loaded(schema: &str, policies: &str) -> Result<Arc<Bundle>, BrowserPolicyUnavailable> {
    load(schema, policies).map(Arc::new)
}

static SHIPPED: LazyLock<Result<Arc<Bundle>, BrowserPolicyUnavailable>> =
    LazyLock::new(|| loaded(SCHEMA, POLICIES));

/// The Cedar evaluator for the browser bridge.
#[derive(Clone)]
pub struct CedarBrowserPolicyEvaluator {
    bundle: Arc<Bundle>,
}

impl CedarBrowserPolicyEvaluator {
    /// Load and strictly validate the checked-in schema and policies.
    pub fn validated() -> Result<Self, BrowserPolicyUnavailable> {
        SHIPPED.clone().map(|bundle| Self { bundle })
    }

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
    bundle: &Bundle,
    principal: Entity,
    action: &str,
    resource: Entity,
    context: Context,
) -> Result<BrowserDecision, BrowserPolicyUnavailable> {
    let schema = &bundle.schema;
    let request = Request::new(
        principal.uid(),
        uid(ACTION, action)?,
        resource.uid(),
        context,
        Some(schema),
    )
    .map_err(|_| BrowserPolicyUnavailable)?;
    let entities = Entities::from_entities([principal, resource], Some(schema))
        .map_err(|_| BrowserPolicyUnavailable)?;
    let response = Authorizer::new().is_authorized(&request, &bundle.policies, &entities);
    if response.diagnostics().errors().next().is_some() {
        return Err(BrowserPolicyUnavailable);
    }
    let mut rules: Vec<String> = response
        .diagnostics()
        .reason()
        .map(ToString::to_string)
        .collect();
    rules.sort();
    Ok(match response.decision() {
        Decision::Allow => BrowserDecision::Allow { rules },
        Decision::Deny => BrowserDecision::Refuse { rules },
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
        uid(entity_type, id)?,
        attributes
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value))
            .collect::<HashMap<_, _>>(),
        HashSet::new(),
    )
    .map_err(|_| BrowserPolicyUnavailable)
}

fn uid(entity_type: &str, id: &str) -> Result<EntityUid, BrowserPolicyUnavailable> {
    let entity_type =
        EntityTypeName::from_str(entity_type).map_err(|_| BrowserPolicyUnavailable)?;
    Ok(EntityUid::from_type_name_and_id(
        entity_type,
        EntityId::new(id),
    ))
}

#[cfg(test)]
#[path = "../../../../tests/conversation/browser_policy_table.rs"]
mod table;
