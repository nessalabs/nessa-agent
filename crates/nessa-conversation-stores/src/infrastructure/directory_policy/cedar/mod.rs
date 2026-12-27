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
use crate::domain::{
    DirectoryCommandRule, DirectoryConstraint, DirectoryRuleEffect, DirectorySubjectKind,
};
use crate::infrastructure::validated::Validated;

struct DirectoryPolicyFacts<'a> {
    subject: &'static str,
    operation: &'a str,
    within: bool,
    enforced_exec_boundary: bool,
    approval: &'a str,
    approver: &'a str,
    manage: (&'a str, bool, bool, bool),
    program: &'a str,
    argv: &'a [Box<str>],
}

/// Cedar adapter for the application's directory policy port.
pub struct CedarDirectoryPolicyEvaluator;

struct DirectoryBundle {
    schema: Schema,
    base: PolicySet,
    rule_sets: RuleSets,
}

impl DirectoryBundle {
    fn from_sources(schema: &str, policy: &str) -> Result<Self, ()> {
        let (schema, _) = Schema::from_cedarschema_str(schema).map_err(|_| ())?;
        let base: PolicySet = policy.parse().map_err(|_| ())?;
        if base
            .policies()
            .any(|policy| policy.annotation("id").is_none())
        {
            return Err(());
        }
        if !Validator::new(schema.clone())
            .validate(&base, ValidationMode::Strict)
            .validation_passed()
        {
            return Err(());
        }
        Ok(Self {
            schema,
            base,
            rule_sets: Validated::new(),
        })
    }
}

impl DirectoryPolicyEvaluator for CedarDirectoryPolicyEvaluator {
    fn evaluate(
        &self,
        subject: DirectorySubjectKind,
        constraint: Option<&DirectoryConstraint>,
        operation: &DirectoryOperation,
    ) -> Result<DirectoryPolicyAnswer, DirectoryPolicyError> {
        BASE.as_ref()
            .map_err(|()| DirectoryPolicyError::Unavailable)?
            .evaluate(subject, constraint, operation)
    }
}

impl DirectoryPolicyEvaluator for DirectoryBundle {
    fn evaluate(
        &self,
        subject: DirectorySubjectKind,
        constraint: Option<&DirectoryConstraint>,
        operation: &DirectoryOperation,
    ) -> Result<DirectoryPolicyAnswer, DirectoryPolicyError> {
        if constraint.is_some_and(|constraint| constraint.revision() <= 0) {
            return Err(DirectoryPolicyError::InvalidFacts);
        }
        let none: &[Box<str>] = &[];
        let (within, enforced_exec_boundary, program, argv) = match operation {
            DirectoryOperation::Read { within } | DirectoryOperation::Write { within, .. } => {
                (*within, false, "", none)
            }
            DirectoryOperation::Exec {
                within,
                enforced_boundary,
                command,
                ..
            } => (
                *within,
                *enforced_boundary,
                command.program(),
                command.argv(),
            ),
            DirectoryOperation::Tool | DirectoryOperation::Manage { .. } => {
                (false, false, "", none)
            }
        };
        let manage = match operation {
            DirectoryOperation::Manage {
                action,
                paired,
                owns_target,
                target_active,
            } => (*action, *paired, *owns_target, *target_active),
            _ => ("", true, false, false),
        };
        let approval = operation.approval();
        let approver = match approval.and_then(|approval| approval.answerer.as_ref()) {
            Some(answerer) if answerer.owner => "owner",
            Some(_) => "other",
            None => "none",
        };
        evaluate(
            self,
            constraint,
            &DirectoryPolicyFacts {
                subject: match subject {
                    DirectorySubjectKind::Principal => "principal",
                    DirectorySubjectKind::Receiver => "receiver",
                    DirectorySubjectKind::Project => "project",
                },
                operation: operation.name(),
                within,
                enforced_exec_boundary,
                approval: approval.map_or("not_asked", |approval| approval.answer),
                approver,
                manage,
                program,
                argv,
            },
        )
        .map_err(|()| DirectoryPolicyError::Unavailable)
    }
}

type RuleSets = Validated<(), Vec<DirectoryCommandRule>, Result<Arc<PolicySet>, ()>>;

static BASE: LazyLock<Result<DirectoryBundle, ()>> = LazyLock::new(|| {
    DirectoryBundle::from_sources(
        include_str!("schema.cedarschema"),
        include_str!("policy.cedar"),
    )
});

fn evaluate(
    bundle: &DirectoryBundle,
    constraint: Option<&DirectoryConstraint>,
    facts: &DirectoryPolicyFacts<'_>,
) -> Result<DirectoryPolicyAnswer, ()> {
    let (schema, base) = (&bundle.schema, &bundle.base);
    let (capabilities, rules) = match constraint {
        Some(DirectoryConstraint::Live { grant, .. }) => (
            crate::for_stores::directory_facts(grant.capabilities()),
            grant.command_rules(),
        ),
        _ => ([false; 3], &[][..]),
    };
    let policies = bundle
        .rule_sets
        .get(&(), rules, || command_policies(schema, base, rules))?;
    let mut context = json!({
        "subject":facts.subject,
        "within":facts.within,"enforced_exec_boundary":facts.enforced_exec_boundary,
        "approval":facts.approval,"approver":facts.approver,
        "manage":facts.manage.0,"paired":facts.manage.1,
        "owns_target":facts.manage.2,"target_active":facts.manage.3,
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
        .map(|id| {
            policies
                .policy(id)
                .and_then(|policy| policy.annotation("id"))
                .map_or_else(|| id.to_string(), str::to_owned)
                .into_boxed_str()
        })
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
            attr("within"),
            attr("exec"),
            json!({"==":{"left":attr("approval"),"right":{"Value":"allowed"}}}),
            json!({"==":{"left":attr("approver"),"right":{"Value":"owner"}}}),
        ];
        if rule.effect() == DirectoryRuleEffect::Deny {
            conditions.push(attr("enforced_exec_boundary"));
        }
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

#[cfg(feature = "own-tests")]
#[cfg(test)]
#[path = "../../../../tests/conversation/directory_policy.rs"]
mod tests;
