use cedar_policy::{
    Authorizer, Context, Decision, Entities, Entity, EntityId, EntityTypeName, EntityUid, Policy,
    PolicyId, PolicySet, Request, RestrictedExpression, Schema, ValidationMode, Validator,
};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::str::FromStr;
use std::sync::{Arc, LazyLock};

use crate::application::{
    standing_principal, OwnCall, PermissionRulePolicyEvaluator, PermissionRuleUnavailable,
    RuleChange, RulePrincipal, RuleSettlement, RuleSubject, StoredPermissionRule,
};
use crate::infrastructure::validated::Validated;
use nessa_agent_domain::agent_execution::permissions::PermissionEffect;
use nessa_agent_domain::agent_execution::permissions::TurnStanding;

use nessa_agent_ports::agent_execution::providers::ApprovalMode;

const SCHEMA: &str = include_str!("schema.json");
const RULES: &str = include_str!("rules.cedar");
const PREFIX: &str = "permission.rule.";
const OWNER: &str = "Nessa::Owner";
const GRANT: &str = "Nessa::Grant";
const TOOL: &str = "Nessa::Tool";
const OWN_CALL: &str = "Nessa::OwnCall";
const SESSION: &str = "Nessa::Session";
const ACTION: &str = "Nessa::Action";

struct Bundle {
    schema: Schema,
    policies: PolicySet,
}

fn load(schema: &str, rules: &str) -> Result<Bundle, PermissionRuleUnavailable> {
    let schema = Schema::from_json_str(schema).map_err(|_| PermissionRuleUnavailable)?;
    let parsed = PolicySet::from_str(rules).map_err(|_| PermissionRuleUnavailable)?;
    let mut policies = PolicySet::new();
    for policy in parsed.policies() {
        let id = policy
            .annotation("id")
            .ok_or(PermissionRuleUnavailable)?
            .to_owned();
        if id.starts_with(PREFIX) {
            return Err(PermissionRuleUnavailable);
        }
        policies
            .add(policy.new_id(PolicyId::new(&id)))
            .map_err(|_| PermissionRuleUnavailable)?;
    }
    let bundle = Bundle { schema, policies };
    validate(&bundle.schema, &bundle.policies)?;
    Ok(bundle)
}

fn validate(schema: &Schema, policies: &PolicySet) -> Result<(), PermissionRuleUnavailable> {
    let validation = Validator::new(schema.clone()).validate(policies, ValidationMode::Strict);
    if validation.validation_passed_without_warnings() {
        Ok(())
    } else {
        Err(PermissionRuleUnavailable)
    }
}

type RuleSets =
    Validated<(), Vec<StoredPermissionRule>, Result<Arc<PolicySet>, PermissionRuleUnavailable>>;

struct Loaded {
    bundle: Bundle,
    rule_sets: RuleSets,
}

fn loaded(schema: &str, rules: &str) -> Result<Arc<Loaded>, PermissionRuleUnavailable> {
    Ok(Arc::new(Loaded {
        bundle: load(schema, rules)?,
        rule_sets: Validated::new(),
    }))
}

static SHIPPED: LazyLock<Result<Arc<Loaded>, PermissionRuleUnavailable>> =
    LazyLock::new(|| loaded(SCHEMA, RULES));

#[derive(Clone)]
pub struct CedarPermissionRuleEvaluator {
    loaded: Arc<Loaded>,
}

impl CedarPermissionRuleEvaluator {
    pub(in super::super) fn validated() -> Result<Self, PermissionRuleUnavailable> {
        SHIPPED.clone().map(|loaded| Self { loaded })
    }

    #[cfg(feature = "own-tests")]
    #[cfg(test)]
    fn from_sources(schema: &str, rules: &str) -> Result<Self, PermissionRuleUnavailable> {
        loaded(schema, rules).map(|loaded| Self { loaded })
    }
}

impl PermissionRulePolicyEvaluator for CedarPermissionRuleEvaluator {
    fn own_call_rule(
        &self,
        standing: TurnStanding,
        call: &OwnCall<'_>,
    ) -> Result<Option<String>, PermissionRuleUnavailable> {
        let bundle = &self.loaded.bundle;
        let text = |text: &str| RestrictedExpression::new_string(text.to_owned());
        let names = call.arguments.iter().flatten().map(|name| text(name));
        let attributes = [
            ("server", text(call.server)),
            ("tool", text(call.tool)),
            (
                "readable",
                RestrictedExpression::new_bool(call.arguments.is_some()),
            ),
            ("arguments", RestrictedExpression::new_set(names)),
        ];
        let present = standing == TurnStanding::OwnerPresent;
        let context = Context::from_pairs([(
            "ownerPresent".to_owned(),
            RestrictedExpression::new_bool(present),
        )])
        .map_err(|_| PermissionRuleUnavailable)?;
        let response = authorized(
            bundle,
            &bundle.policies,
            principal(standing_principal(standing))?,
            "call.own",
            entity(OWN_CALL, "call", attributes)?,
            context,
        )?;
        let mut rules: Vec<String> = response
            .diagnostics()
            .reason()
            .filter(|_| response.decision() == Decision::Allow)
            .map(ToString::to_string)
            .collect();
        rules.sort();
        Ok(rules.into_iter().next())
    }

    fn may_act_without_review(
        &self,
        who: RulePrincipal,
        preset: ApprovalMode,
    ) -> Result<bool, PermissionRuleUnavailable> {
        let bundle = &self.loaded.bundle;
        let mode = RestrictedExpression::new_string(preset.as_str().to_owned());
        let response = authorized(
            bundle,
            &bundle.policies,
            principal(who)?,
            "review.skip",
            entity(SESSION, "session", [("approvalMode", mode)])?,
            Context::empty(),
        )?;
        Ok(response.decision() == Decision::Allow)
    }

    fn settle(
        &self,
        principal_kind: RulePrincipal,
        workspace: &str,
        source: &str,
        tool: &str,
        site: Option<&str>,
        rules: &[StoredPermissionRule],
    ) -> Result<RuleSettlement, PermissionRuleUnavailable> {
        if rules.is_empty() {
            return Ok(RuleSettlement::Ask);
        }
        let bundle = &self.loaded.bundle;
        let policies = self.loaded.rule_sets.get(&(), rules, || {
            let mut policies = bundle.policies.clone();
            for rule in rules {
                if !grantable(bundle, rule)? {
                    continue;
                }
                policies
                    .add(rule_policy(rule)?)
                    .map_err(|_| PermissionRuleUnavailable)?;
            }
            validate(&bundle.schema, &policies)?;
            Ok(Arc::new(policies))
        })?;
        let response = authorized(
            bundle,
            &policies,
            principal(principal_kind)?,
            "rule.settle",
            tool_entity(tool, source, site)?,
            context(workspace)?,
        )?;
        let decision = response.decision();
        let mut rule_ids: Vec<String> = response
            .diagnostics()
            .reason()
            .map(ToString::to_string)
            .filter_map(|id| id.strip_prefix(PREFIX).map(str::to_owned))
            .filter(|id| {
                rules.iter().any(|rule| {
                    &rule.id == id
                        && matches!(
                            (decision, rule.effect),
                            (Decision::Allow, PermissionEffect::Allow)
                                | (Decision::Deny, PermissionEffect::Deny)
                        )
                })
            })
            .collect();
        rule_ids.sort();
        let rule_id = rule_ids.into_iter().next();
        Ok(match (decision, rule_id) {
            (Decision::Allow, Some(rule_id)) => RuleSettlement::Allow { rule_id },
            (Decision::Deny, Some(rule_id)) => RuleSettlement::Deny { rule_id },
            _ => RuleSettlement::Ask,
        })
    }

    fn may(
        &self,
        who: RulePrincipal,
        change: RuleChange,
        grant: Option<RuleSubject<'_>>,
    ) -> Result<bool, PermissionRuleUnavailable> {
        let bundle = &self.loaded.bundle;
        let action = match change {
            RuleChange::Grant => "rule.grant",
            RuleChange::Revoke => "rule.revoke",
            RuleChange::List => "rule.list",
        };
        let Some((tool, site)) = grant_target(change, grant) else {
            return Ok(false);
        };
        let response = authorized(
            bundle,
            &bundle.policies,
            principal(who)?,
            action,
            tool_entity(
                tool,
                crate::domain::ToolSource::any_agent()
                    .ok_or(PermissionRuleUnavailable)?
                    .name(),
                site,
            )?,
            Context::empty(),
        )?;
        Ok(response.decision() == Decision::Allow)
    }
}

fn grant_target<'a>(
    change: RuleChange,
    grant: Option<RuleSubject<'a>>,
) -> Option<(&'a str, Option<&'a str>)> {
    match change {
        RuleChange::Grant => grant.map(|grant| (grant.tool, grant.site)),
        RuleChange::Revoke | RuleChange::List => Some(("rule", None)),
    }
}

fn grantable(
    bundle: &Bundle,
    rule: &StoredPermissionRule,
) -> Result<bool, PermissionRuleUnavailable> {
    let response = authorized(
        bundle,
        &bundle.policies,
        principal(RulePrincipal::Owner)?,
        "rule.grant",
        tool_entity(&rule.tool, &rule.source, rule.site.as_deref())?,
        Context::empty(),
    )?;
    Ok(response.decision() == Decision::Allow)
}

fn authorized(
    bundle: &Bundle,
    policies: &PolicySet,
    principal: Entity,
    action: &str,
    resource: Entity,
    context: Context,
) -> Result<cedar_policy::Response, PermissionRuleUnavailable> {
    let schema = &bundle.schema;
    let request = Request::new(
        principal.uid(),
        uid(ACTION, action)?,
        resource.uid(),
        context,
        Some(schema),
    )
    .map_err(|_| PermissionRuleUnavailable)?;
    let entities = Entities::from_entities([principal, resource], Some(schema))
        .map_err(|_| PermissionRuleUnavailable)?;
    let response = Authorizer::new().is_authorized(&request, policies, &entities);
    if response.diagnostics().errors().next().is_some() {
        return Err(PermissionRuleUnavailable);
    }
    Ok(response)
}

fn rule_policy(rule: &StoredPermissionRule) -> Result<Policy, PermissionRuleUnavailable> {
    let id = format!("{PREFIX}{}", rule.id);
    let effect = match rule.effect {
        PermissionEffect::Allow => "permit",
        PermissionEffect::Deny => "forbid",
    };
    let policy = json!({
        "annotations": { "id": id },
        "effect": effect,
        "principal": { "op": "All" },
        "action": { "op": "==", "entity": { "type": ACTION, "id": "rule.settle" } },
        "resource": { "op": "is", "entity_type": TOOL },
        "conditions": [{
            "kind": "when",
            "body": and(
                equals(attr("resource", "name"), value(&rule.tool)),
                and(
                    equals(attr("resource", "source"), value(&rule.source)),
                    and(
                        equals(attr("context", "workspace"), value(&rule.workspace)),
                        site_matches(rule.site.as_deref()),
                    ),
                ),
            )
        }]
    });
    Policy::from_json(Some(PolicyId::new(&id)), policy).map_err(|_| PermissionRuleUnavailable)
}

fn and(left: Value, right: Value) -> Value {
    json!({ "&&": { "left": left, "right": right } })
}

fn equals(left: Value, right: Value) -> Value {
    json!({ "==": { "left": left, "right": right } })
}

fn attr(var: &str, name: &str) -> Value {
    json!({ ".": { "left": { "Var": var }, "attr": name } })
}

fn value(text: &str) -> Value {
    json!({ "Value": text })
}

fn site_matches(site: Option<&str>) -> Value {
    let has_site = json!({ "has": { "left": { "Var": "resource" }, "attr": "site" } });
    match site {
        Some(site) => and(has_site, equals(attr("resource", "site"), value(site))),
        None => json!({ "!": { "arg": has_site } }),
    }
}

fn context(workspace: &str) -> Result<Context, PermissionRuleUnavailable> {
    Context::from_pairs([(
        "workspace".to_owned(),
        RestrictedExpression::new_string(workspace.to_owned()),
    )])
    .map_err(|_| PermissionRuleUnavailable)
}

fn principal(who: RulePrincipal) -> Result<Entity, PermissionRuleUnavailable> {
    let (kind, id) = match who {
        RulePrincipal::Owner => (OWNER, "owner"),
        RulePrincipal::Grant => (GRANT, "grant"),
    };
    entity(kind, id, [])
}

fn tool_entity(
    name: &str,
    source: &str,
    site: Option<&str>,
) -> Result<Entity, PermissionRuleUnavailable> {
    let mut attributes = vec![
        ("name", RestrictedExpression::new_string(name.to_owned())),
        (
            "source",
            RestrictedExpression::new_string(source.to_owned()),
        ),
    ];
    if let Some(site) = site.filter(|site| !site.is_empty()) {
        attributes.push(("site", RestrictedExpression::new_string(site.to_owned())));
    }
    entity(TOOL, &format!("{source}/{name}"), attributes)
}

fn entity(
    entity_type: &str,
    id: &str,
    attributes: impl IntoIterator<Item = (&'static str, RestrictedExpression)>,
) -> Result<Entity, PermissionRuleUnavailable> {
    Entity::new(
        uid(entity_type, id)?,
        attributes
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value))
            .collect::<HashMap<_, _>>(),
        HashSet::new(),
    )
    .map_err(|_| PermissionRuleUnavailable)
}

fn uid(entity_type: &str, id: &str) -> Result<EntityUid, PermissionRuleUnavailable> {
    let entity_type =
        EntityTypeName::from_str(entity_type).map_err(|_| PermissionRuleUnavailable)?;
    Ok(EntityUid::from_type_name_and_id(
        entity_type,
        EntityId::new(id),
    ))
}

#[cfg(feature = "own-tests")]
#[cfg(test)]
#[path = "../../../../tests/conversation/permission_rule_evaluator.rs"]
mod tests;
