use cedar_policy::{Context, Entity, Policy, PolicyId, PolicySet, RestrictedExpression};
use nessa_cedar::{entity_uid, CedarBundle, CedarOutcome};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, LazyLock};

use crate::application::{
    standing_principal, OwnCall, PermissionRulePolicyEvaluator, PermissionRuleUnavailable,
    RuleChange, RuleDraft, RulePrincipal, RuleSettlement, StoredPermissionRule,
};
use crate::domain::{one_name, own_server, server_and_tool, CallReach, RuleReach};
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
const RULE: &str = "Nessa::Rule";
const OWN_CALL: &str = "Nessa::OwnCall";
const SESSION: &str = "Nessa::Session";
const ACTION: &str = "Nessa::Action";

type RuleSets =
    Validated<(), Vec<StoredPermissionRule>, Result<Arc<PolicySet>, PermissionRuleUnavailable>>;

struct Loaded {
    bundle: CedarBundle,
    rule_sets: RuleSets,
}

fn loaded(schema: &str, rules: &str) -> Result<Arc<Loaded>, PermissionRuleUnavailable> {
    let bundle = CedarBundle::from_json_schema_files(schema, &[rules], &[PREFIX])
        .map_err(|_| PermissionRuleUnavailable)?;
    Ok(Arc::new(Loaded {
        bundle,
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
        let outcome = authorized(
            bundle,
            bundle.policies(),
            principal(standing_principal(standing))?,
            "call.own",
            entity(OWN_CALL, "call", attributes)?,
            context,
        )?;
        Ok(outcome
            .allowed
            .then(|| outcome.reasons.into_iter().next())
            .flatten())
    }

    fn may_act_without_review(
        &self,
        who: RulePrincipal,
        preset: ApprovalMode,
    ) -> Result<bool, PermissionRuleUnavailable> {
        let bundle = &self.loaded.bundle;
        let mode = RestrictedExpression::new_string(preset.as_str().to_owned());
        let outcome = authorized(
            bundle,
            bundle.policies(),
            principal(who)?,
            "review.skip",
            entity(SESSION, "session", [("approvalMode", mode)])?,
            Context::empty(),
        )?;
        Ok(outcome.allowed)
    }

    fn settle(
        &self,
        principal_kind: RulePrincipal,
        workspace: &str,
        source: &str,
        call: &CallReach,
        rules: &[StoredPermissionRule],
    ) -> Result<RuleSettlement, PermissionRuleUnavailable> {
        if rules.is_empty() {
            return Ok(RuleSettlement::Ask);
        }
        let bundle = &self.loaded.bundle;
        let policies = self.loaded.rule_sets.get(&(), rules, || {
            let mut extra = Vec::new();
            for rule in rules {
                if rule.effect == PermissionEffect::Allow && !grantable(bundle, rule)? {
                    continue;
                }
                extra.push(rule_policy(rule)?);
            }
            let policies = bundle
                .with_extra_policies(extra)
                .map_err(|_| PermissionRuleUnavailable)?;
            Ok(Arc::new(policies))
        })?;
        let outcome = authorized(
            bundle,
            &policies,
            principal(principal_kind)?,
            "rule.settle",
            call_entity(call, source)?,
            context(workspace)?,
        )?;
        let rule_id = outcome
            .reasons
            .into_iter()
            .filter_map(|id| id.strip_prefix(PREFIX).map(str::to_owned))
            .find(|id| {
                rules.iter().any(|rule| {
                    &rule.id == id
                        && matches!(
                            (outcome.allowed, rule.effect),
                            (true, PermissionEffect::Allow) | (false, PermissionEffect::Deny)
                        )
                })
            });
        Ok(match (outcome.allowed, rule_id) {
            (true, Some(rule_id)) => RuleSettlement::Allow { rule_id },
            (false, Some(rule_id)) => RuleSettlement::Deny { rule_id },
            _ => RuleSettlement::Ask,
        })
    }

    fn may(
        &self,
        who: RulePrincipal,
        change: RuleChange,
        grant: Option<RuleDraft<'_>>,
    ) -> Result<bool, PermissionRuleUnavailable> {
        let bundle = &self.loaded.bundle;
        let action = match change {
            RuleChange::Grant => "rule.grant",
            RuleChange::Revoke => "rule.revoke",
            RuleChange::List => "rule.list",
        };
        let draft = match (change, grant) {
            (RuleChange::Grant, None) => return Ok(false),
            (RuleChange::Grant, Some(draft)) => draft,
            (RuleChange::Revoke | RuleChange::List, _) => RuleDraft {
                tool: "rule",
                reach: &RuleReach::Tool,
                effect: PermissionEffect::Deny,
            },
        };
        let outcome = authorized(
            bundle,
            bundle.policies(),
            principal(who)?,
            action,
            rule_entity(&draft)?,
            Context::empty(),
        )?;
        Ok(outcome.allowed)
    }
}

fn grantable(
    bundle: &CedarBundle,
    rule: &StoredPermissionRule,
) -> Result<bool, PermissionRuleUnavailable> {
    let draft = RuleDraft {
        tool: &rule.tool,
        reach: &rule.reach,
        effect: rule.effect,
    };
    let outcome = authorized(
        bundle,
        bundle.policies(),
        principal(RulePrincipal::Owner)?,
        "rule.grant",
        rule_entity(&draft)?,
        Context::empty(),
    )?;
    Ok(outcome.allowed)
}

fn authorized(
    bundle: &CedarBundle,
    policies: &PolicySet,
    principal: Entity,
    action: &str,
    resource: Entity,
    context: Context,
) -> Result<CedarOutcome, PermissionRuleUnavailable> {
    let action = entity_uid(ACTION, action).map_err(|_| PermissionRuleUnavailable)?;
    let request = bundle
        .request(principal.uid(), action, resource.uid(), context)
        .map_err(|_| PermissionRuleUnavailable)?;
    let entities = bundle
        .entities([principal, resource])
        .map_err(|_| PermissionRuleUnavailable)?;
    bundle
        .evaluate_with_policies(policies, &request, &entities)
        .map_err(|_| PermissionRuleUnavailable)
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
                equals(attr("resource", "source"), value(&rule.source)),
                and(
                    equals(attr("context", "workspace"), value(&rule.workspace)),
                    covers(rule),
                ),
            )
        }]
    });
    Policy::from_json(Some(PolicyId::new(&id)), policy).map_err(|_| PermissionRuleUnavailable)
}

fn and(left: Value, right: Value) -> Value {
    json!({ "&&": { "left": left, "right": right } })
}

fn or(left: Value, right: Value) -> Value {
    json!({ "||": { "left": left, "right": right } })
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

fn covers(rule: &StoredPermissionRule) -> Value {
    let allows = rule.effect == PermissionEffect::Allow;
    let (server, tool) = server_and_tool(&rule.tool);
    let named = equals(attr("resource", "name"), value(&one_name(server, tool)));
    let kind = |kind| equals(attr("resource", "kind"), value(kind));
    let has = |name: &str, target: &str| {
        let present = json!({ "has": { "left": { "Var": "resource" }, "attr": name } });
        and(present, equals(attr("resource", name), value(target)))
    };
    let below = |folder| {
        let folders = if allows { "folders" } else { "under" };
        contains(attr("resource", folders), value(folder))
    };
    match &rule.reach {
        RuleReach::Tool if allows => and(and(named, kind("tool")), attr("resource", "plain")),
        RuleReach::Tool => named,
        RuleReach::Command(command) if allows => {
            and(has("command", command), attr("resource", "plain"))
        }
        RuleReach::Command(command) => has("command", command),
        RuleReach::Reading(folder) if allows => and(kind("read"), below(folder)),
        RuleReach::Reading(folder) => {
            let reads = or(or(kind("read"), kind("search")), kind("files"));
            and(reads, below(folder))
        }
        RuleReach::Changes(folder) if allows => and(kind("change"), below(folder)),
        RuleReach::Changes(folder) => {
            let changes = or(kind("change"), kind("files"));
            and(changes, or(below(folder), touches_above(folder)))
        }
        RuleReach::Site(site) => and(named, has(if allows { "site" } else { "host" }, site)),
    }
}

fn contains(set: Value, member: Value) -> Value {
    json!({ "contains": { "left": set, "right": member } })
}

fn touches_above(folder: &str) -> Value {
    let above = Path::new(folder).ancestors().filter_map(Path::to_str);
    let above: Vec<Value> = above.map(value).collect();
    json!({ "containsAny": { "left": attr("resource", "touched"), "right": { "Set": above } } })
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

fn text(value: &str) -> RestrictedExpression {
    RestrictedExpression::new_string(value.to_owned())
}

fn texts(values: &[String]) -> RestrictedExpression {
    RestrictedExpression::new_set(values.iter().map(|value| text(value)))
}

fn call_entity(call: &CallReach, source: &str) -> Result<Entity, PermissionRuleUnavailable> {
    let mut attributes = vec![
        ("name", text(call.tool())),
        ("source", text(source)),
        ("kind", text(call.kind().name())),
        ("plain", RestrictedExpression::new_bool(call.plain())),
        ("folders", texts(call.folders())),
        ("under", texts(call.under())),
        ("touched", texts(call.touched())),
    ];
    attributes.extend(call.command().map(|command| ("command", text(command))));
    attributes.extend(call.site().map(|site| ("site", text(site))));
    attributes.extend(call.host().map(|host| ("host", text(host))));
    entity(TOOL, &format!("{source}/{}", call.tool()), attributes)
}

fn rule_entity(draft: &RuleDraft<'_>) -> Result<Entity, PermissionRuleUnavailable> {
    let (server, tool) = server_and_tool(draft.tool);
    let allows = draft.effect == PermissionEffect::Allow;
    let flag = RestrictedExpression::new_bool;
    let attributes = [
        ("tool", text(tool)),
        ("served", flag(server.is_some())),
        ("own", flag(server.is_some_and(own_server))),
        ("kind", text(draft.reach.kind_on(draft.tool).name())),
        ("reach", text(draft.reach.name())),
        ("allows", flag(allows)),
        ("pushes", flag(draft.reach.pushes())),
    ];
    entity(RULE, "rule", attributes)
}

fn entity(
    entity_type: &str,
    id: &str,
    attributes: impl IntoIterator<Item = (&'static str, RestrictedExpression)>,
) -> Result<Entity, PermissionRuleUnavailable> {
    Entity::new(
        entity_uid(entity_type, id).map_err(|_| PermissionRuleUnavailable)?,
        attributes
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value))
            .collect::<HashMap<_, _>>(),
        HashSet::new(),
    )
    .map_err(|_| PermissionRuleUnavailable)
}

#[cfg(feature = "own-tests")]
#[cfg(test)]
#[path = "../../../../tests/conversation/permission_rule_evaluator.rs"]
mod tests;
