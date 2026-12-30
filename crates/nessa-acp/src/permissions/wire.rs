use super::super::fields::{identifier, string};
use crate::json_rpc::{protocol, success, RpcId};
use nessa_agent_domain::agent_execution::permissions::{
    LastingChoices, PermissionDecision, PermissionEffect, PermissionOfferPolicy, PermissionOption,
    PermissionOptionId, PermissionOptions, PermissionScope, MAX_REVIEW_OPTIONS,
    MAX_REVIEW_OPTION_LABEL_BYTES,
};
use nessa_agent_ports::agent_execution::agents::AgentError;
use nessa_agent_ports::agent_execution::permissions::{
    once_option, remember_effect, REMEMBER_ALLOW, REMEMBER_DENY,
};
use serde_json::{json, Value};
use std::collections::HashSet;

/// Whether a harness's persistent kinds are offered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PersistentKinds {
    /// OpenCode: `allow_always` and `reject_always` carry no boundary here.
    Drop,
    /// Claude and Codex: keep one only where the harness offers no once
    /// choice of the same effect, so the review can still be answered. What
    /// the harness would remember is wider than what the question named, and
    /// Nessa can neither show it nor take it back.
    Keep,
}

pub(crate) fn permission_cancel(id: &RpcId) -> Value {
    success(id, json!({"outcome":{"outcome":"cancelled"}}))
}
pub(crate) fn selected(id: &RpcId, option: &str) -> Value {
    success(
        id,
        json!({"outcome":{"outcome":"selected","optionId":option}}),
    )
}
/// A selected option plus the reason the deadline recorded.
///
/// The reason is `_meta`, which a harness may show its model and must not be
/// required to. A person's answer does not use this: their selection carries
/// no deadline reason.
pub(crate) fn selected_because(id: &RpcId, option: &str, reason: &str) -> Value {
    success(
        id,
        json!({
            "outcome": {"outcome": "selected", "optionId": option},
            "_meta": {"deadlineReason": reason}
        }),
    )
}
#[cfg(test)]
pub(crate) fn permission_options(
    params: &Value,
    config: &PermissionOfferPolicy,
) -> Result<PermissionOptions, AgentError> {
    admit(
        params,
        config,
        PersistentKinds::Drop,
        &LastingChoices::default(),
    )
}

/// Parse `params` the way [`permission_options`] does.
///
/// `persistent` says what becomes of `allow_always` / `reject_always`. One that
/// is kept is a request-scoped choice with its own id, marked as remembered by
/// the harness. `lasting` adds Nessa's saved rules beside them, in the
/// host's words, only when a once choice of the same effect survived, so the current
/// review can still be answered with that once choice.
pub(crate) fn admit(
    params: &Value,
    config: &PermissionOfferPolicy,
    persistent: PersistentKinds,
    lasting: &LastingChoices,
) -> Result<PermissionOptions, AgentError> {
    let options = params
        .get("options")
        .and_then(Value::as_array)
        .ok_or_else(|| protocol("missing permission options"))?;
    let mut seen = HashSet::new();
    let mut admitted = Vec::new();
    for option in options {
        let id = PermissionOptionId::new(identifier(option, "optionId")?)
            .map_err(|error| protocol(&error.to_string()))?;
        if remember_effect(id.as_str()).is_some() {
            return Err(protocol("permission option id is reserved"));
        }
        if !seen.insert(id.clone()) {
            return Err(protocol("duplicate permission option"));
        }
        let label = string(option, "name")?;
        if label.trim().is_empty() {
            return Err(protocol("empty permission option label"));
        }
        if label.len() > MAX_REVIEW_OPTION_LABEL_BYTES {
            return Err(protocol("permission option label too long"));
        }
        let (effect, harness_persistent) = match string(option, "kind")? {
            "allow_once" => (PermissionEffect::Allow, false),
            "reject_once" => (PermissionEffect::Deny, false),
            "allow_always" if persistent == PersistentKinds::Keep => {
                (PermissionEffect::Allow, true)
            }
            "reject_always" if persistent == PersistentKinds::Keep => {
                (PermissionEffect::Deny, true)
            }
            "allow_always" | "reject_always" => continue,
            _ => return Err(protocol("unknown permission option kind")),
        };
        let option = PermissionOption::new(
            id,
            label,
            PermissionDecision::new(effect, PermissionScope::request()),
        )
        .map_err(|error| protocol(&error.to_string()))?;
        admitted.push(if harness_persistent {
            option.kept_by_the_harness()
        } else {
            option
        });
    }
    let once = [PermissionEffect::Allow, PermissionEffect::Deny]
        .map(|effect| once_option(&admitted, effect).is_some());
    admitted.retain(|option| {
        let allows = option.decision().effect() == PermissionEffect::Allow;
        !option.kept_by_harness() || !once[usize::from(!allows)]
    });
    append_lasting(&mut admitted, lasting)?;
    if admitted.len() > MAX_REVIEW_OPTIONS {
        return Err(protocol("too many permission options"));
    }
    PermissionOptions::new(admitted, config).map_err(|error| protocol(&error.to_string()))
}

fn append_lasting(
    admitted: &mut Vec<PermissionOption>,
    lasting: &LastingChoices,
) -> Result<(), AgentError> {
    let mut chosen = Vec::new();
    for (id, label, effect) in [
        (REMEMBER_ALLOW, &lasting.always, PermissionEffect::Allow),
        (REMEMBER_DENY, &lasting.never, PermissionEffect::Deny),
    ] {
        let Some(label) = label.clone() else {
            continue;
        };
        if once_option(admitted, effect).is_none() {
            continue;
        }
        let id = PermissionOptionId::new(id).map_err(|error| protocol(&error.to_string()))?;
        let decision = PermissionDecision::new(effect, PermissionScope::request());
        let option = PermissionOption::new(id, label, decision)
            .map_err(|error| protocol(&error.to_string()))?;
        chosen.push(option);
    }
    admitted.append(&mut chosen);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn lasting() -> LastingChoices {
        LastingChoices {
            always: Some("Always allow this command".into()),
            never: Some("Never allow this command".into()),
        }
    }
    const NONE: &LastingChoices = &LastingChoices {
        always: None,
        never: None,
    };

    #[test]
    fn permission_mapping_filters_through_domain_configuration_without_downgrading_scope() {
        let options = json!({"options":[
            {"optionId":"allow", "kind":"allow_once", "name":"Allow"},
            {"optionId":"deny", "kind":"reject_once", "name":"Deny"},
            {"optionId":"persistent", "kind":"allow_always", "name":"Always allow"}
        ]});
        let deny = PermissionDecision::new(PermissionEffect::Deny, PermissionScope::request());
        let config = PermissionOfferPolicy::new(vec![deny.clone()]).unwrap();
        let admitted = permission_options(&options, &config).unwrap();
        assert_eq!(admitted.choices().len(), 1);
        assert_eq!(admitted.choices()[0].id().as_str(), "deny");
        assert_eq!(admitted.choices()[0].decision(), &deny);
        for rejected in [
            json!({"options":[{"optionId":"same","kind":"allow_always","name":"Always"},{"optionId":"same","kind":"reject_once","name":"Deny"}]}),
            json!({"options":[{"optionId":"persistent","kind":"allow_always","name":"Always"}]}),
            json!({"options":[{"optionId":"deny","kind":"reject_once","name":" "}]}),
        ] {
            assert!(permission_options(&rejected, &config).is_err());
        }
    }

    #[test]
    fn spec_lasting_004_only_nessa_offers_a_lasting_choice() {
        let options = json!({"options":[
            {"optionId":"allow", "kind":"allow_once", "name":"Allow"},
            {"optionId":"session", "kind":"allow_always", "name":"Always allow"},
            {"optionId":"deny", "kind":"reject_once", "name":"Deny"},
            {"optionId":"never", "kind":"reject_always", "name":"Always deny"}
        ]});
        let once = PermissionOfferPolicy::once_only();
        let offered = |options: &Value, lasting: &LastingChoices| -> Vec<(String, String, bool)> {
            admit(options, &once, PersistentKinds::Keep, lasting)
                .unwrap()
                .choices()
                .iter()
                .map(|option| {
                    let id = option.id().as_str().to_owned();
                    (id, option.label().to_owned(), option.kept_by_harness())
                })
                .collect()
        };
        let own = |id: &str, label: &str| (id.to_owned(), label.to_owned(), false);
        let mut expected = vec![own("allow", "Allow"), own("deny", "Deny")];
        assert_eq!(offered(&options, NONE), expected);
        expected.push(own("nessa.remember.deny", "Never allow this command"));
        let never = LastingChoices {
            always: None,
            ..lasting()
        };
        assert_eq!(offered(&options, &never), expected);
        let always = own("nessa.remember.allow", "Always allow this command");
        expected.insert(2, always);
        assert_eq!(offered(&options, &lasting()), expected);
        let only_persistent = json!({"options":[
            {"optionId":"always", "kind":"allow_always", "name":"Always"},
            {"optionId":"deny", "kind":"reject_once", "name":"Deny"},
        ]});
        assert_eq!(
            offered(&only_persistent, &lasting()),
            [
                ("always".to_owned(), "Always".to_owned(), true),
                own("deny", "Deny"),
                own("nessa.remember.deny", "Never allow this command"),
            ]
        );
    }

    #[test]
    fn a_provider_option_cannot_use_a_remember_id() {
        let reserved = json!({"options":[
            {"optionId":"allow", "kind":"allow_once", "name":"Allow"},
            {"optionId":"nessa.remember.allow", "kind":"allow_once", "name":"Always allow in this project"}
        ]});
        let once = PermissionOfferPolicy::once_only();
        assert!(admit(&reserved, &once, PersistentKinds::Keep, &lasting()).is_err());
        assert!(admit(&reserved, &once, PersistentKinds::Drop, NONE).is_err());
        let deny = json!({"options":[
            {"optionId":"nessa.remember.deny", "kind":"reject_once", "name":"Always deny"}
        ]});
        assert!(admit(&deny, &once, PersistentKinds::Keep, NONE).is_err());
    }
    #[test]
    fn choices_a_review_cannot_carry_are_refused_with_the_request() {
        let once = PermissionOfferPolicy::once_only();
        let fits = json!({"options":[
            {"optionId":"allow", "kind":"allow_once", "name":"x".repeat(MAX_REVIEW_OPTION_LABEL_BYTES)}
        ]});
        assert!(admit(&fits, &once, PersistentKinds::Drop, NONE).is_ok());
        let long = json!({"options":[
            {"optionId":"allow", "kind":"allow_once", "name":"x".repeat(MAX_REVIEW_OPTION_LABEL_BYTES + 1)}
        ]});
        assert!(admit(&long, &once, PersistentKinds::Drop, NONE).is_err());
        let many = |count: usize| {
            json!({"options": (0..count)
                .map(|index| json!({"optionId": format!("allow-{index}"), "kind": "allow_once", "name": "Allow"}))
                .collect::<Vec<_>>()})
        };
        assert!(admit(
            &many(MAX_REVIEW_OPTIONS),
            &once,
            PersistentKinds::Drop,
            NONE
        )
        .is_ok());
        assert!(admit(
            &many(MAX_REVIEW_OPTIONS + 1),
            &once,
            PersistentKinds::Drop,
            NONE
        )
        .is_err());
    }
}
