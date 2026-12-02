use super::CedarDirectoryPolicyEvaluator;
use crate::{
    application::{
        DirectoryAnswerer, DirectoryApproval, DirectoryCommand, DirectoryDenialReason,
        DirectoryOperation, DirectoryPolicyAnswer, DirectoryPolicyError, DirectoryPolicyEvaluator,
    },
    domain::{
        DirectoryCapabilities, DirectoryCapability, DirectoryCommandRule, DirectoryConstraint,
        DirectoryGrant, DirectoryResource, DirectoryRuleEffect, DirectorySubject,
        DirectorySubjectKind, MAX_DIRECTORY_ARGV_ITEMS, MAX_DIRECTORY_ARGV_PATTERN_BYTES,
        MAX_DIRECTORY_PATH_BYTES, MAX_DIRECTORY_RULES, MAX_DIRECTORY_SELECTOR_BYTES,
    },
};

fn live(values: &[DirectoryCapability], rules: Vec<DirectoryCommandRule>) -> DirectoryConstraint {
    DirectoryConstraint::Live {
        resource: DirectoryResource::from_canonical("local".into(), "/fixture".into()).unwrap(),
        grant: DirectoryGrant::new(DirectoryCapabilities::new(values).unwrap(), rules).unwrap(),
        revision: 1,
    }
}

fn args(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).into()).collect()
}

fn rule(effect: DirectoryRuleEffect, argv: &[&str]) -> DirectoryCommandRule {
    DirectoryCommandRule::new(effect, "fixture".into(), args(argv)).unwrap()
}

fn exec(within: bool, enforced_boundary: bool, argv: &[&str]) -> DirectoryOperation {
    DirectoryOperation::Exec {
        within,
        enforced_boundary,
        approval: allowed_by(true),
        command: DirectoryCommand::new("fixture".into(), args(argv)).unwrap(),
    }
}

fn observe(state: &DirectoryConstraint, operation: &DirectoryOperation) -> DirectoryPolicyAnswer {
    let evaluator: &dyn DirectoryPolicyEvaluator = &CedarDirectoryPolicyEvaluator;
    evaluator.evaluate(Some(state), operation).unwrap()
}

fn write(within: bool, owner_approved: bool) -> DirectoryOperation {
    DirectoryOperation::Write {
        within,
        approval: if owner_approved {
            allowed_by(true)
        } else {
            DirectoryApproval::not_asked()
        },
    }
}

fn allowed_by(owner: bool) -> DirectoryApproval {
    DirectoryApproval {
        review: "review-1".into(),
        answer: "allowed",
        answerer: Some(DirectoryAnswerer {
            principal: if owner { "owner" } else { "peer" }.into(),
            owner,
        }),
    }
}

fn default_denial() -> DirectoryPolicyAnswer {
    DirectoryPolicyAnswer::Deny(DirectoryDenialReason::DefaultDeny)
}

#[test]
fn resource_identity_and_grant_inputs_are_bounded() {
    let principal = DirectorySubject::new(DirectorySubjectKind::Principal, "same".into()).unwrap();
    let receiver = DirectorySubject::new(DirectorySubjectKind::Receiver, "same".into()).unwrap();
    assert_ne!(principal, receiver);
    assert_eq!(principal.kind(), DirectorySubjectKind::Principal);
    assert_eq!(principal.id(), receiver.id());
    let bounded = "é".repeat(MAX_DIRECTORY_SELECTOR_BYTES / 2);
    assert!(DirectorySubject::new(DirectorySubjectKind::Receiver, bounded.clone()).is_ok());
    for invalid in [" ".into(), "bad\nrecord".into(), format!("{bounded}x")] {
        assert!(DirectorySubject::new(DirectorySubjectKind::Receiver, invalid).is_err());
    }

    let path = format!("/{}", "a".repeat(MAX_DIRECTORY_PATH_BYTES - 1));
    assert!(DirectoryResource::from_canonical("local".into(), path.clone()).is_ok());
    assert!(DirectoryResource::from_canonical("local".into(), format!("{path}a")).is_err());
    assert!(DirectoryCapabilities::new(&[]).is_err());
    let caps = DirectoryCapabilities::new(&[DirectoryCapability::Exec]).unwrap();
    let maximum = rule(DirectoryRuleEffect::Allow, &[]);
    assert!(DirectoryGrant::new(caps, vec![maximum.clone(); MAX_DIRECTORY_RULES]).is_ok());
    assert!(DirectoryGrant::new(caps, vec![maximum; MAX_DIRECTORY_RULES + 1]).is_err());
    let pattern = "é".repeat(MAX_DIRECTORY_ARGV_PATTERN_BYTES / 2);
    assert!(DirectoryCommandRule::new(
        DirectoryRuleEffect::Allow,
        "fixture".into(),
        vec![pattern.clone()]
    )
    .is_ok());
    assert!(DirectoryCommandRule::new(
        DirectoryRuleEffect::Allow,
        "fixture".into(),
        vec![format!("{pattern}x")]
    )
    .is_err());
    assert_eq!(
        DirectoryCommand::new(
            "fixture".into(),
            vec!["arg".into(); MAX_DIRECTORY_ARGV_ITEMS + 1]
        ),
        Err(DirectoryPolicyError::InvalidFacts)
    );
}

#[test]
fn cedar_requires_live_grant_inside_the_boundary_and_exact_path_capability() {
    let within = DirectoryOperation::Read { within: true };
    assert_eq!(
        CedarDirectoryPolicyEvaluator.evaluate(None, &within),
        Ok(default_denial())
    );
    assert_eq!(
        observe(&DirectoryConstraint::Revoked { revision: 1 }, &within),
        default_denial()
    );
    let read = live(&[DirectoryCapability::Read], vec![]);
    assert!(matches!(
        observe(&read, &within),
        DirectoryPolicyAnswer::Permit { policy_ids } if !policy_ids.is_empty()
    ));
    assert_eq!(
        observe(&read, &DirectoryOperation::Read { within: false }),
        default_denial()
    );
    assert_eq!(observe(&read, &write(true, true)), default_denial());
    let writer = live(&[DirectoryCapability::Write], vec![]);
    assert!(matches!(
        observe(&writer, &write(true, true)),
        DirectoryPolicyAnswer::Permit { .. }
    ));
    // A write the owner did not allow, or outside the folder, is refused.
    assert_eq!(observe(&writer, &write(true, false)), default_denial());
    assert_eq!(observe(&writer, &write(false, true)), default_denial());
    // Only an allow from this computer's owner counts: a peer's allow, or
    // the owner's denial, is refused.
    for approval in [
        allowed_by(false),
        DirectoryApproval {
            answer: "denied",
            ..allowed_by(true)
        },
    ] {
        let operation = DirectoryOperation::Write {
            within: true,
            approval,
        };
        assert_eq!(observe(&writer, &operation), default_denial());
    }
    // No tool other than Nessa's own is admitted under any grant.
    let every = live(
        &[
            DirectoryCapability::Read,
            DirectoryCapability::Write,
            DirectoryCapability::Exec,
        ],
        vec![rule(DirectoryRuleEffect::Allow, &[])],
    );
    assert_eq!(observe(&every, &DirectoryOperation::Tool), default_denial());
    assert_eq!(
        CedarDirectoryPolicyEvaluator
            .evaluate(Some(&DirectoryConstraint::Revoked { revision: 0 }), &within),
        Err(DirectoryPolicyError::InvalidFacts)
    );
}

#[test]
fn cedar_matched_forbid_is_distinct_from_default_deny_as_the_rule_order_changes() {
    let allow = rule(DirectoryRuleEffect::Allow, &[]);
    let deny = rule(DirectoryRuleEffect::Deny, &["blocked*"]);
    let orders = [
        (
            vec![allow.clone(), deny.clone()],
            "directory.command.1.forbid",
        ),
        (vec![deny, allow], "directory.command.0.forbid"),
    ];
    for (rules, forbid) in orders.iter().chain(&orders).cloned() {
        let state = live(&[DirectoryCapability::Exec], rules);
        assert!(matches!(
            observe(&state, &exec(true, true, &["blocked-value"])),
            DirectoryPolicyAnswer::Deny(DirectoryDenialReason::MatchedForbids { policy_ids })
                if policy_ids.len() == 1 && &*policy_ids[0] == forbid
        ));
        assert!(matches!(
            observe(&state, &exec(true, true, &["ordinary", "second"])),
            DirectoryPolicyAnswer::Permit { .. }
        ));
        // With no enforced sandbox, exec is forbidden by name, whatever
        // the rules allow.
        assert!(matches!(
            observe(&state, &exec(true, false, &["ordinary"])),
            DirectoryPolicyAnswer::Deny(DirectoryDenialReason::MatchedForbids { policy_ids })
                if policy_ids.iter().any(|id| &**id == "directory.exec.requires_boundary")
        ));
    }
}

#[test]
fn only_the_owners_own_session_manages_folder_grants() {
    let evaluator = CedarDirectoryPolicyEvaluator;
    let manage = |action, paired, owns_target, target_active| {
        evaluator
            .evaluate(
                None,
                &DirectoryOperation::Manage {
                    action,
                    paired,
                    owns_target,
                    target_active,
                },
            )
            .unwrap()
    };
    let allowed = |answer| matches!(answer, DirectoryPolicyAnswer::Permit { .. });
    assert!(allowed(manage("share", false, true, true)));
    assert!(allowed(manage("revoke", false, true, false)));
    assert!(allowed(manage("list", false, false, false)));
    for (action, paired, owns, active) in [
        ("share", true, true, true),
        ("share", false, false, true),
        ("share", false, true, false),
        ("revoke", false, false, true),
        ("list", true, true, true),
    ] {
        assert!(
            !allowed(manage(action, paired, owns, active)),
            "{action} {paired} {owns} {active}"
        );
    }
}
