//! Policy answers without any persistence or claim of audited authorization.

use cedar_policy::{
    Authorizer, Context, Decision, Entities, EntityUid, Policy, PolicyId, PolicySet, Request,
    Schema, ValidationMode, Validator,
};
use serde_json::{json, Value};
use std::sync::{Arc, LazyLock};

use crate::application::{
    DirectoryDenialReason, DirectoryOperation, DirectoryPolicyAnswer, DirectoryPolicyError,
    DirectoryPolicyEvaluator,
};
use crate::domain::{DirectoryCommandRule, DirectoryGrantState, DirectoryRuleEffect};
use crate::infrastructure::validated::Validated;

struct DirectoryPolicyFacts<'a> {
    operation: &'a str,
    within: bool,
    enforced_exec_boundary: bool,
    program: &'a str,
    argv: &'a [Box<str>],
}

/// Cedar adapter for the application's unmounted observation port.
pub struct CedarDirectoryPolicyEvaluator;

impl DirectoryPolicyEvaluator for CedarDirectoryPolicyEvaluator {
    fn evaluate(
        &self,
        state: &DirectoryGrantState,
        operation: &DirectoryOperation,
    ) -> Result<DirectoryPolicyAnswer, DirectoryPolicyError> {
        if matches!(
            state,
            DirectoryGrantState::Live { revision, .. }
                | DirectoryGrantState::Revoked { revision } if *revision <= 0
        ) {
            return Err(DirectoryPolicyError::InvalidFacts);
        }
        let (operation, within, enforced_exec_boundary, program, argv) = match operation {
            DirectoryOperation::Read { within } => ("read", *within, false, "", &[][..]),
            DirectoryOperation::Write { within } => ("write", *within, false, "", &[][..]),
            DirectoryOperation::Exec {
                within,
                enforced_boundary,
                command,
            } => (
                "exec",
                *within,
                *enforced_boundary,
                command.program(),
                command.argv(),
            ),
        };
        evaluate(
            state,
            &DirectoryPolicyFacts {
                operation,
                within,
                enforced_exec_boundary,
                program,
                argv,
            },
        )
        .map_err(|()| DirectoryPolicyError::Unavailable)
    }
}

type RuleSets = Validated<(), Vec<DirectoryCommandRule>, Result<Arc<PolicySet>, ()>>;

static BASE: LazyLock<Result<(Schema, PolicySet), ()>> = LazyLock::new(|| {
    let (schema, _) =
        Schema::from_cedarschema_str(include_str!("schema.cedarschema")).map_err(|_| ())?;
    Ok((
        schema,
        include_str!("policy.cedar").parse().map_err(|_| ())?,
    ))
});

static RULE_SETS: LazyLock<RuleSets> = LazyLock::new(Validated::new);

fn evaluate(
    state: &DirectoryGrantState,
    facts: &DirectoryPolicyFacts<'_>,
) -> Result<DirectoryPolicyAnswer, ()> {
    let (schema, base) = BASE.as_ref().map_err(|_| ())?;
    let (live, capabilities, rules) = match state {
        DirectoryGrantState::Live { grant, .. } => {
            (true, grant.capabilities().facts(), grant.command_rules())
        }
        _ => (false, [false; 3], &[][..]),
    };
    let policies = RULE_SETS.get(&(), rules, || command_policies(schema, base, rules))?;
    let mut context = json!({
        "live":live,"within":facts.within,"enforced_exec_boundary":facts.enforced_exec_boundary,
        "read":capabilities[0],"write":capabilities[1],"exec":capabilities[2],
        "operation":facts.operation,"program":facts.program,"argc":facts.argv.len(),
    });
    for position in 0..crate::domain::MAX_DIRECTORY_ARGV_ITEMS {
        context[format!("arg{position}")] = json!(facts
            .argv
            .get(position)
            .map_or("", |argument| argument.as_ref()));
    }
    let entity = |value: &str| -> Result<EntityUid, ()> { value.parse().map_err(|_| ()) };
    let request = Request::new(
        entity("DirectorySubject::\"selected\"")?,
        entity("Action::\"directory\"")?,
        entity("DirectoryResource::\"selected\"")?,
        Context::from_json_value(context, None).map_err(|_| ())?,
        Some(schema),
    )
    .map_err(|_| ())?;
    let answer = Authorizer::new().is_authorized(&request, &policies, &Entities::empty());
    if answer.diagnostics().errors().next().is_some() {
        return Err(());
    }
    let mut policy_ids: Vec<Box<str>> = answer
        .diagnostics()
        .reason()
        .map(|id| id.to_string().into_boxed_str())
        .collect();
    policy_ids.sort_unstable();
    let policy_ids = policy_ids.into_boxed_slice();
    Ok(match answer.decision() {
        Decision::Allow => DirectoryPolicyAnswer::Permit { policy_ids },
        Decision::Deny if policy_ids.is_empty() => {
            DirectoryPolicyAnswer::Deny(DirectoryDenialReason::DefaultDeny)
        }
        Decision::Deny => {
            DirectoryPolicyAnswer::Deny(DirectoryDenialReason::MatchedForbids { policy_ids })
        }
    })
}

fn command_policies(
    schema: &Schema,
    base: &PolicySet,
    rules: &[DirectoryCommandRule],
) -> Result<Arc<PolicySet>, ()> {
    let mut policies = base.clone();
    for (index, rule) in rules.iter().enumerate() {
        let effect = match rule.effect() {
            DirectoryRuleEffect::Allow => "permit",
            DirectoryRuleEffect::Deny => "forbid",
        };
        let id = PolicyId::new(format!("directory.command.{index}.{effect}"));
        let mut conditions = vec![
            json!({"==":{"left":attr("operation"),"right":{"Value":"exec"}}}),
            json!({"==":{"left":attr("program"),"right":{"Value":rule.program()}}}),
            attr("live"),
            attr("within"),
            attr("exec"),
            attr("enforced_exec_boundary"),
        ];
        if !rule.argv().is_empty() {
            conditions
                .push(json!({"==":{"left":attr("argc"),"right":{"Value":rule.argv().len()}}}));
            for (position, pattern) in rule.argv().iter().enumerate() {
                conditions.push(json!({"like":{
                    "left":attr(&format!("arg{position}")),
                    "pattern":like(pattern)
                }}));
            }
        }
        let policy = Policy::from_json(Some(id), json!({
            "effect": effect,
            "principal": {"op":"All"}, "action": {"op":"All"}, "resource": {"op":"All"},
            "conditions":conditions.into_iter().map(|body|json!({"kind":"when","body":body})).collect::<Vec<_>>()
        })).map_err(|_| ())?;
        policies.add(policy).map_err(|_| ())?;
    }
    if !Validator::new(schema.clone())
        .validate(&policies, ValidationMode::Strict)
        .validation_passed()
    {
        return Err(());
    }
    Ok(Arc::new(policies))
}

fn attr(name: &str) -> Value {
    json!({".":{"left":{"Var":"context"},"attr":name}})
}

fn like(pattern: &str) -> Vec<Value> {
    let mut elements = Vec::new();
    for (index, literal) in pattern.split('*').enumerate() {
        if index > 0 {
            elements.push(json!("Wildcard"));
        }
        if !literal.is_empty() {
            elements.push(json!({"Literal":literal}));
        }
    }
    elements
}

#[cfg(test)]
#[path = "../../../../tests/conversation/directory_policy.rs"]
mod tests;
