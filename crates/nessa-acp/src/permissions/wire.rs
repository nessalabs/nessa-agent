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
    /// Claude and Codex: keep them, as a request-scoped choice with the
    /// harness's own option id. Nessa does not replace that choice.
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
/// `persistent` keeps Claude and Codex `allow_always` / `reject_always` as
/// request-scoped choices with their own ids. They are not given a session
/// or application scope: the harness remembers them, and the id is how that
/// memory is selected. `lasting` adds Nessa's saved rules beside them, in the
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
    fn claude_and_codex_keep_harness_persistent_choices_and_can_add_project_rules() {
        let options = json!({"options":[
            {"optionId":"allow", "kind":"allow_once", "name":"Allow"},
            {"optionId":"session", "kind":"allow_always", "name":"Always allow"},
            {"optionId":"deny", "kind":"reject_once", "name":"Deny"},
            {"optionId":"never", "kind":"reject_always", "name":"Always deny"}
        ]});
        let once = PermissionOfferPolicy::once_only();
        let kept = admit(&options, &once, PersistentKinds::Keep, NONE).unwrap();
        let ids: Vec<_> = kept
            .choices()
            .iter()
            .map(|option| option.id().as_str())
            .collect();
        assert_eq!(ids, ["allow", "session", "deny", "never"]);
        let harness_kept: Vec<_> = kept
            .choices()
            .iter()
            .filter(|option| option.kept_by_harness())
            .map(|option| option.id().as_str())
            .collect();
        assert_eq!(harness_kept, ["session", "never"]);
        assert!(kept.choices().iter().all(|option| {
            *option.decision().scope()
                == nessa_agent_domain::agent_execution::permissions::PermissionScope::request()
        }));
        let remembered = admit(&options, &once, PersistentKinds::Keep, &lasting()).unwrap();
        let ids: Vec<_> = remembered
            .choices()
            .iter()
            .map(|option| option.id().as_str())
            .collect();
        assert_eq!(
            ids,
            [
                "allow",
                "session",
                "deny",
                "never",
                "nessa.remember.allow",
                "nessa.remember.deny"
            ]
        );
        assert_eq!(
            once_option(remembered.choices(), PermissionEffect::Allow)
                .unwrap()
                .id()
                .as_str(),
            "allow"
        );
        let words: Vec<_> = remembered.choices()[4..]
            .iter()
            .map(PermissionOption::label)
            .collect();
        assert_eq!(
            words,
            ["Always allow this command", "Never allow this command"]
        );
        let never = LastingChoices {
            always: None,
            ..lasting()
        };
        let offered = admit(&options, &once, PersistentKinds::Keep, &never).unwrap();
        assert_eq!(
            offered.choices().last().unwrap().id().as_str(),
            "nessa.remember.deny"
        );
        assert_eq!(offered.choices().len(), 5);
        let only_persistent = json!({"options":[
            {"optionId":"always", "kind":"allow_always", "name":"Always"}
        ]});
        let passed = admit(&only_persistent, &once, PersistentKinds::Keep, &lasting()).unwrap();
        assert_eq!(passed.choices().len(), 1);
        assert_eq!(passed.choices()[0].id().as_str(), "always");
        assert!(once_option(passed.choices(), PermissionEffect::Allow).is_none());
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
