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
        call: &CallReach,
        rules: &[StoredPermissionRule],
    ) -> Result<RuleSettlement, PermissionRuleUnavailable> {
        if rules.is_empty() {
            return Ok(RuleSettlement::Ask);
        }
        let bundle = &self.loaded.bundle;
        let policies = self.loaded.rule_sets.get(&(), rules, || {
            let mut policies = bundle.policies.clone();
            for rule in rules {
                if rule.effect == PermissionEffect::Allow && !grantable(bundle, rule)? {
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
            call_entity(call, source)?,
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
        let response = authorized(
            bundle,
            &bundle.policies,
            principal(who)?,
            action,
            rule_entity(&draft)?,
            Context::empty(),
        )?;
        Ok(response.decision() == Decision::Allow)
    }
}

fn grantable(
    bundle: &Bundle,
    rule: &StoredPermissionRule,
) -> Result<bool, PermissionRuleUnavailable> {
    let draft = RuleDraft {
        tool: &rule.tool,
        reach: &rule.reach,
        effect: rule.effect,
    };
    let response = authorized(
        bundle,
        &bundle.policies,
        principal(RulePrincipal::Owner)?,
        "rule.grant",
        rule_entity(&draft)?,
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
        RuleReach::Tool if allows => and(named, kind("tool")),
        RuleReach::Tool => named,
        RuleReach::Command(command) if allows => {
            and(has("command", command), attr("resource", "plain"))
        }
        RuleReach::Command(command) => has("command", command),
        RuleReach::Reading(folder) if allows => and(kind("read"), below(folder)),
        RuleReach::Reading(folder) => and(or(kind("read"), kind("search")), below(folder)),
        RuleReach::Changes(folder) => and(kind("change"), below(folder)),
        RuleReach::Site(site) => and(named, has("site", site)),
    }
}

fn contains(set: Value, member: Value) -> Value {
    json!({ "contains": { "left": set, "right": member } })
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
    ];
    attributes.extend(call.command().map(|command| ("command", text(command))));
    attributes.extend(call.site().map(|site| ("site", text(site))));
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
mod tests {
    use super::*;
    use crate::application::{asked_about, call_reach};
    use nessa_agent_domain::agent_execution::permissions::{ReviewedCall, RuleSubject};
    use nessa_agent_ports::agent_execution::permissions::ActionContext;

    fn granted() -> ActionContext {
        ActionContext::new("owner", "surface", "request").unwrap()
    }

    fn rule(
        id: &str,
        effect: PermissionEffect,
        tool: &str,
        workspace: &str,
    ) -> StoredPermissionRule {
        StoredPermissionRule {
            id: id.to_owned(),
            revision: "3".to_owned(),
            workspace: workspace.to_owned(),
            source: "claude".to_owned(),
            tool: tool.to_owned(),
            reach: reach_of(tool),
            effect,
            granted_by: granted(),
        }
    }

    fn reach_of(tool: &str) -> RuleReach {
        match tool {
            "Bash" => RuleReach::Command("ls".to_owned()),
            _ => RuleReach::Tool,
        }
    }

    fn asked(tool: &str) -> CallReach {
        let call = ReviewedCall::named(tool, r#"{"command":"ls"}"#);
        call_reach(&call, "/work")
    }

    fn on_site(tool: &str, site: &str) -> CallReach {
        asked_about(RuleSubject::Site { tool, site }, "/work").unwrap()
    }

    #[test]
    fn an_allow_rule_answers_only_that_tool_in_that_workspace() {
        let evaluator = CedarPermissionRuleEvaluator::validated().unwrap();
        let rules = [rule("rule-a", PermissionEffect::Allow, "Bash", "/work")];
        assert_eq!(
            evaluator
                .settle(
                    RulePrincipal::Owner,
                    "/work",
                    "claude",
                    &asked("Bash"),
                    &rules
                )
                .unwrap(),
            RuleSettlement::Allow {
                rule_id: "rule-a".to_owned()
            }
        );
        assert_eq!(
            evaluator
                .settle(
                    RulePrincipal::Owner,
                    "/other",
                    "claude",
                    &asked("Bash"),
                    &rules
                )
                .unwrap(),
            RuleSettlement::Ask
        );
        assert_eq!(
            evaluator
                .settle(
                    RulePrincipal::Grant,
                    "/work",
                    "codex",
                    &asked("Bash"),
                    &rules
                )
                .unwrap(),
            RuleSettlement::Ask
        );
        assert_eq!(
            evaluator
                .settle(
                    RulePrincipal::Owner,
                    "/work",
                    "claude",
                    &asked("Read"),
                    &rules
                )
                .unwrap(),
            RuleSettlement::Ask
        );
    }

    #[test]
    fn a_deny_rule_denies_and_a_miss_asks() {
        let evaluator = CedarPermissionRuleEvaluator::validated().unwrap();
        let rules = [rule("rule-d", PermissionEffect::Deny, "Bash", "/work")];
        assert_eq!(
            evaluator
                .settle(
                    RulePrincipal::Grant,
                    "/work",
                    "claude",
                    &asked("Bash"),
                    &rules
                )
                .unwrap(),
            RuleSettlement::Deny {
                rule_id: "rule-d".to_owned()
            }
        );
        assert_eq!(
            evaluator
                .settle(RulePrincipal::Owner, "/work", "claude", &asked("Bash"), &[])
                .unwrap(),
            RuleSettlement::Ask
        );
    }

    #[test]
    fn a_changed_rule_set_settles_by_its_own_rows() {
        let evaluator = CedarPermissionRuleEvaluator::validated().unwrap();
        let allow = [rule("rule-a", PermissionEffect::Allow, "Bash", "/work")];
        let deny = [rule("rule-d", PermissionEffect::Deny, "Bash", "/work")];
        let settle = |rules: &[StoredPermissionRule]| {
            evaluator
                .settle(
                    RulePrincipal::Owner,
                    "/work",
                    "claude",
                    &asked("Bash"),
                    rules,
                )
                .unwrap()
        };
        for _ in 0..2 {
            assert_eq!(
                settle(&allow),
                RuleSettlement::Allow {
                    rule_id: "rule-a".to_owned()
                }
            );
            assert_eq!(
                settle(&deny),
                RuleSettlement::Deny {
                    rule_id: "rule-d".to_owned()
                }
            );
        }
    }

    #[test]
    fn a_site_rule_answers_only_that_site() {
        let evaluator = CedarPermissionRuleEvaluator::validated().unwrap();
        let mut rule = rule("rule-s", PermissionEffect::Allow, "browser_read", "/work");
        rule.reach = RuleReach::Site("wiki.corp.example".to_owned());
        let rules = [rule];
        assert_eq!(
            evaluator
                .settle(
                    RulePrincipal::Owner,
                    "/work",
                    "claude",
                    &on_site("browser_read", "wiki.corp.example"),
                    &rules,
                )
                .unwrap(),
            RuleSettlement::Allow {
                rule_id: "rule-s".to_owned()
            }
        );
        assert_eq!(
            evaluator
                .settle(
                    RulePrincipal::Owner,
                    "/work",
                    "claude",
                    &on_site("browser_read", "grafana.acme.example"),
                    &rules,
                )
                .unwrap(),
            RuleSettlement::Ask
        );
        assert_eq!(
            evaluator
                .settle(
                    RulePrincipal::Owner,
                    "/work",
                    "claude",
                    &asked("Bash"),
                    &rules
                )
                .unwrap(),
            RuleSettlement::Ask
        );
    }

    type OwnAsk = (TurnStanding, OwnCall<'static>, Option<&'static str>);

    const STANDINGS: [TurnStanding; 3] = [
        TurnStanding::OwnerPresent,
        TurnStanding::OwnerAway,
        TurnStanding::Other,
    ];

    fn history_asks() -> Vec<OwnAsk> {
        let own = r#"{"limit":5}"#;
        let mut asks = Vec::new();
        let mut ask = |server, tool, arguments, expected| {
            for standing in STANDINGS {
                asks.push((standing, OwnCall::of(server, tool, arguments), expected));
            }
        };
        for tool in ["read_transcript", "search_transcript", "read_attachment"] {
            ask("nessa-agents", tool, own, Some("nessa.own-history"));
            ask("other", tool, own, None);
        }
        ask("nessa-agents", "send_message", own, None);
        for arguments in [r#"{"threadId":"c"}"#, r#"{"threadId":null}"#, "[]", ""] {
            ask("nessa-agents", "read_transcript", arguments, None);
        }
        asks
    }

    fn harmless_calls() -> Vec<(&'static str, &'static str, &'static str)> {
        vec![
            ("nessa-agents", "read_window", "{}"),
            ("nessa-agents", "arrange_window", r#"{"panel":"open"}"#),
            (
                "nessa-agents",
                "show_panel_tab",
                r#"{"plugin":"p","id":"i"}"#,
            ),
            ("nessa-agents", "open_thread", r#"{"threadId":"t"}"#),
            ("nessa-agents", "focus_pane", r#"{"threadId":"t"}"#),
            ("nessa-agents", "close_pane", r#"{"threadId":"t"}"#),
            ("nessa-bookmarks", "list_bookmarks", r#"{"after":"a"}"#),
            ("nessa-workflows", "list_schedules", "{}"),
            (
                "nessa-workflows",
                "schedule_message",
                r#"{"text":"Time's up","inMinutes":5,"name":"Tea"}"#,
            ),
            (
                "nessa-workflows",
                "schedule_message",
                r#"{"text":"Now","at":"2026-03-01T09:00:00Z"}"#,
            ),
        ]
    }

    fn calls_that_ask() -> Vec<(&'static str, &'static str, &'static str)> {
        let schedule = |arguments| ("nessa-workflows", "schedule_message", arguments);
        vec![
            schedule(r#"{"text":"t","cron":"* * * * *","timeZone":"UTC"}"#),
            schedule(r#"{"text":"t","inMinutes":5,"cron":null}"#),
            schedule(r#"{"text":"t","inMinutes":5,"timeZone":"UTC"}"#),
            schedule(r#"{"text":"t","inMinutes":5,"conversationId":"c"}"#),
            schedule(r#"{"inMinutes":5,"scheduleId":"s"}"#),
            schedule(r#"{"text":"t","inMinutes":5,"new":1}"#),
            schedule("[]"),
            schedule(""),
            (
                "nessa-workflows",
                "delete_schedule",
                r#"{"scheduleId":"s"}"#,
            ),
            ("nessa-workflows", "save_workflow", "{}"),
            ("nessa-workflows", "read_window", "{}"),
            ("nessa-bookmarks", "change_bookmarks", r#"{"steps":[]}"#),
            ("nessa-bookmarks", "list_bookmarks", "not json"),
            ("nessa-agents", "send_message", "{}"),
            ("nessa-agents", "create_thread", "{}"),
            ("nessa-agents", "close_thread", "{}"),
            ("nessa-agents", "read_window", "null"),
            ("nessa-agents", "list_bookmarks", "{}"),
            ("nessa-agents", "schedule_message", r#"{"text":"t"}"#),
            ("other", "schedule_message", r#"{"text":"t"}"#),
            ("other", "read_window", "{}"),
        ]
    }

    fn harmless_asks() -> Vec<OwnAsk> {
        let asks = |calls: Vec<(&'static str, &'static str, &'static str)>, harmless: bool| {
            calls
                .into_iter()
                .flat_map(move |(server, tool, arguments)| {
                    STANDINGS.map(|standing| {
                        let allowed = harmless && standing == TurnStanding::OwnerPresent;
                        (
                            standing,
                            OwnCall::of(server, tool, arguments),
                            allowed.then_some("nessa.harmless"),
                        )
                    })
                })
        };
        asks(harmless_calls(), true)
            .chain(asks(calls_that_ask(), false))
            .collect()
    }

    fn assert_own_calls(asks: Vec<OwnAsk>) {
        let evaluator = CedarPermissionRuleEvaluator::validated().unwrap();
        for (standing, call, expected) in asks {
            assert_eq!(
                evaluator.own_call_rule(standing, &call).unwrap().as_deref(),
                expected,
                "{standing:?} {call:?}"
            );
        }
    }

    #[test]
    fn spec_review_011_only_a_read_of_its_own_history_needs_no_review() {
        assert_own_calls(history_asks());
    }

    #[test]
    fn spec_owncall_001_harmless_calls_in_the_owners_turn() {
        assert_own_calls(harmless_asks());
    }

    #[test]
    fn spec_owncall_002_what_still_asks() {
        let evaluator = CedarPermissionRuleEvaluator::validated().unwrap();
        for (server, tool, arguments) in calls_that_ask() {
            let call = OwnCall::of(server, tool, arguments);
            assert_eq!(
                evaluator
                    .own_call_rule(TurnStanding::OwnerPresent, &call)
                    .unwrap(),
                None,
                "{call:?}"
            );
        }
    }

    fn preset_asks() -> Vec<(RulePrincipal, ApprovalMode, nessa_policy_table::Decision)> {
        use nessa_policy_table::Decision;
        [RulePrincipal::Owner, RulePrincipal::Grant]
            .into_iter()
            .flat_map(|who| {
                [
                    (who, ApprovalMode::Ask, Decision::Deny),
                    (who, ApprovalMode::Auto, Decision::Deny),
                    (who, ApprovalMode::Full, Decision::Allow),
                ]
            })
            .collect()
    }

    #[test]
    fn spec_access_007_only_full_access_skips_the_review() {
        let evaluator = CedarPermissionRuleEvaluator::validated().unwrap();
        for (who, preset, expected) in preset_asks() {
            assert_eq!(
                evaluator.may_act_without_review(who, preset).unwrap(),
                expected == nessa_policy_table::Decision::Allow,
                "{who:?} {preset:?}"
            );
        }
    }

    #[test]
    fn only_the_owner_may_change_rules() {
        let evaluator = CedarPermissionRuleEvaluator::validated().unwrap();
        for change in [RuleChange::Grant, RuleChange::Revoke, RuleChange::List] {
            assert!(evaluator
                .may(RulePrincipal::Owner, change, grant_subject(change))
                .unwrap());
            assert!(!evaluator
                .may(RulePrincipal::Grant, change, grant_subject(change))
                .unwrap());
        }
    }

    fn grant_subject(change: RuleChange) -> Option<RuleDraft<'static>> {
        match change {
            RuleChange::Grant => Some(RuleDraft {
                tool: "mcp__linear__create",
                reach: &RuleReach::Tool,
                effect: PermissionEffect::Allow,
            }),
            RuleChange::Revoke | RuleChange::List => None,
        }
    }

    fn intended(who: RulePrincipal) -> nessa_policy_table::Decision {
        match who {
            RulePrincipal::Owner => nessa_policy_table::Decision::Allow,
            RulePrincipal::Grant => nessa_policy_table::Decision::Deny,
        }
    }

    #[test]
    fn spec_review_007_only_owner_changes_rules() {
        use nessa_policy_table::{Decision, Row};
        #[derive(Clone)]
        enum Asked<'a> {
            Change(Ask),
            Own(TurnStanding, &'a OwnCall<'static>),
            Preset(RulePrincipal, ApprovalMode),
        }
        #[derive(Clone)]
        struct Ask {
            who: RulePrincipal,
            change: RuleChange,
            tool: &'static str,
            reach: RuleReach,
            effect: PermissionEffect,
        }
        let allow = PermissionEffect::Allow;
        let mut rows = Vec::new();
        for who in [RulePrincipal::Owner, RulePrincipal::Grant] {
            for change in [RuleChange::Grant, RuleChange::Revoke, RuleChange::List] {
                rows.push(Row::new(
                    format!("{who:?} {change:?}"),
                    Asked::Change(Ask {
                        who,
                        change,
                        tool: "mcp__linear__create",
                        reach: RuleReach::Tool,
                        effect: allow,
                    }),
                    intended(who),
                ));
            }
        }
        let wiki = || RuleReach::Site("wiki.corp.example".to_owned());
        for tool in [
            "browser_tabs",
            "browser_read",
            "browser_screenshot",
            "browser_navigate",
            "browser_act",
        ] {
            rows.push(Row::new(
                format!("owner grant {tool} without a site"),
                Asked::Change(Ask {
                    who: RulePrincipal::Owner,
                    change: RuleChange::Grant,
                    tool,
                    reach: RuleReach::Tool,
                    effect: allow,
                }),
                Decision::Deny,
            ));
        }
        for tool in ["browser_read", "browser_navigate", "browser_act"] {
            rows.push(Row::new(
                format!("owner grant {tool} for one site"),
                Asked::Change(Ask {
                    who: RulePrincipal::Owner,
                    change: RuleChange::Grant,
                    tool,
                    reach: wiki(),
                    effect: allow,
                }),
                Decision::Allow,
            ));
            rows.push(Row::new(
                format!("a shared user grants {tool} for one site"),
                Asked::Change(Ask {
                    who: RulePrincipal::Grant,
                    change: RuleChange::Grant,
                    tool,
                    reach: wiki(),
                    effect: allow,
                }),
                Decision::Deny,
            ));
        }
        for tool in ["browser_tabs", "browser_screenshot"] {
            rows.push(Row::new(
                format!("owner grant {tool} for one site"),
                Asked::Change(Ask {
                    who: RulePrincipal::Owner,
                    change: RuleChange::Grant,
                    tool,
                    reach: wiki(),
                    effect: allow,
                }),
                Decision::Deny,
            ));
        }
        rows.push(Row::new(
            "owner grant Bash for one site",
            Asked::Change(Ask {
                who: RulePrincipal::Owner,
                change: RuleChange::Grant,
                tool: "Bash",
                reach: wiki(),
                effect: allow,
            }),
            Decision::Deny,
        ));
        let command = |text: &str| RuleReach::Command(text.to_owned());
        let folder = || "/work".to_owned();
        let run = "mcp__nessa-secrets__run_with_secrets";
        let deny = PermissionEffect::Deny;
        for (tool, reach, effect, expected) in [
            ("Bash", RuleReach::Tool, allow, Decision::Deny),
            ("Bash", RuleReach::Tool, deny, Decision::Allow),
            ("Bash", command("npm test"), allow, Decision::Allow),
            ("Bash", command("git push"), allow, Decision::Deny),
            ("Bash", command("git push"), deny, Decision::Allow),
            ("Read", RuleReach::Tool, allow, Decision::Deny),
            ("Read", RuleReach::Reading(folder()), allow, Decision::Allow),
            ("Edit", RuleReach::Tool, allow, Decision::Deny),
            ("Edit", RuleReach::Changes(folder()), allow, Decision::Allow),
            ("Grep", RuleReach::Tool, allow, Decision::Deny),
            ("WebFetch", RuleReach::Tool, allow, Decision::Deny),
            ("WebFetch", wiki(), allow, Decision::Allow),
            (run, command("npm test"), allow, Decision::Deny),
            (run, command("npm test"), deny, Decision::Allow),
            (
                "mcp__nessa__shell",
                command("npm test"),
                allow,
                Decision::Allow,
            ),
            ("mcp__nessa__shell", RuleReach::Tool, allow, Decision::Deny),
            ("mcp.nessa.shell", RuleReach::Tool, allow, Decision::Deny),
            (
                "mcp__nessa-bookmarks__change_bookmarks",
                RuleReach::Tool,
                allow,
                Decision::Deny,
            ),
            (
                "mcp__nessa-bookmarks__change_bookmarks",
                RuleReach::Tool,
                deny,
                Decision::Allow,
            ),
            (
                "mcp__other__run_with_secrets",
                RuleReach::Tool,
                allow,
                Decision::Allow,
            ),
            (
                "mcp__playwright__browser_navigate",
                RuleReach::Tool,
                allow,
                Decision::Allow,
            ),
            (
                "mcp__playwright__browser_tabs",
                RuleReach::Tool,
                deny,
                Decision::Allow,
            ),
            ("browser_read", RuleReach::Tool, deny, Decision::Deny),
            ("browser_navigate", RuleReach::Tool, deny, Decision::Deny),
            ("browser_act", RuleReach::Tool, deny, Decision::Deny),
            ("WebSearch", RuleReach::Tool, allow, Decision::Allow),
            ("Agent", RuleReach::Tool, allow, Decision::Deny),
            ("Agent", RuleReach::Tool, deny, Decision::Allow),
        ] {
            rows.push(Row::new(
                format!("owner saves {effect:?} on {tool} for {reach:?}"),
                Asked::Change(Ask {
                    who: RulePrincipal::Owner,
                    change: RuleChange::Grant,
                    tool,
                    reach,
                    effect,
                }),
                expected,
            ));
        }
        let own: Vec<OwnAsk> = history_asks().into_iter().chain(harmless_asks()).collect();
        for (standing, call, rule) in &own {
            rows.push(Row::new(
                format!("{standing:?} {call:?}"),
                Asked::Own(*standing, call),
                if rule.is_some() {
                    Decision::Allow
                } else {
                    Decision::Deny
                },
            ));
        }
        for (who, preset, expected) in preset_asks() {
            rows.push(Row::new(
                format!("{who:?} in {preset:?}"),
                Asked::Preset(who, preset),
                expected,
            ));
        }
        let report = nessa_policy_table::check(
            RULES,
            |rules| CedarPermissionRuleEvaluator::from_sources(SCHEMA, rules),
            &rows,
            |evaluator, row| {
                let ask = match &row.request {
                    Asked::Change(ask) => ask,
                    Asked::Preset(who, preset) => {
                        return if evaluator.may_act_without_review(*who, *preset).unwrap() {
                            Decision::Allow
                        } else {
                            Decision::Deny
                        };
                    }
                    Asked::Own(standing, call) => {
                        return if evaluator.own_call_rule(*standing, call).unwrap().is_some() {
                            Decision::Allow
                        } else {
                            Decision::Deny
                        };
                    }
                };
                let subject = match ask.change {
                    RuleChange::Grant => Some(RuleDraft {
                        tool: ask.tool,
                        reach: &ask.reach,
                        effect: ask.effect,
                    }),
                    RuleChange::Revoke | RuleChange::List => None,
                };
                if evaluator.may(ask.who, ask.change, subject).unwrap() {
                    Decision::Allow
                } else {
                    Decision::Deny
                }
            },
        );
        report.assert_every_policy_caught(&[]);
    }
}
