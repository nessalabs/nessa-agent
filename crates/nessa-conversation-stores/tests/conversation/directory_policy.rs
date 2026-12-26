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

const PEER: DirectorySubjectKind = DirectorySubjectKind::Receiver;
const PROJECT: DirectorySubjectKind = DirectorySubjectKind::Project;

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
    evaluator.evaluate(PEER, Some(state), operation).unwrap()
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
        CedarDirectoryPolicyEvaluator.evaluate(PEER, None, &within),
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
        CedarDirectoryPolicyEvaluator.evaluate(
            PEER,
            Some(&DirectoryConstraint::Revoked { revision: 0 }),
            &within
        ),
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
        for argv in [&["ordinary"][..], &["blocked-value"][..]] {
            assert!(matches!(
                observe(&state, &exec(true, false, argv)),
                DirectoryPolicyAnswer::Deny(DirectoryDenialReason::MatchedForbids { policy_ids })
                    if policy_ids.len() == 1
                        && &*policy_ids[0] == "directory.exec.requires_boundary"
            ));
        }
    }
}

#[test]
fn only_the_owners_own_session_manages_folder_grants() {
    let evaluator = CedarDirectoryPolicyEvaluator;
    let manage = |action, paired, owns_target, target_active| {
        evaluator
            .evaluate(
                PEER,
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

mod table {
    use super::super::DirectoryBundle;
    use super::*;
    use nessa_policy_table::{Decision, Row};

    const SCHEMA: &str =
        include_str!("../../src/infrastructure/directory_policy/cedar/schema.cedarschema");
    const POLICY: &str =
        include_str!("../../src/infrastructure/directory_policy/cedar/policy.cedar");

    enum Grant {
        None,
        Revoked,
        Live(&'static [DirectoryCapability]),
    }

    struct Ask {
        subject: DirectorySubjectKind,
        grant: Grant,
        rules: &'static [(DirectoryRuleEffect, &'static [&'static str])],
        operation: fn() -> DirectoryOperation,
    }

    fn manage(
        action: &'static str,
        paired: bool,
        owns_target: bool,
        target_active: bool,
    ) -> DirectoryOperation {
        DirectoryOperation::Manage {
            action,
            paired,
            owns_target,
            target_active,
        }
    }

    const ALL: &[DirectoryCapability] = &[
        DirectoryCapability::Read,
        DirectoryCapability::Write,
        DirectoryCapability::Exec,
    ];
    const READ: &[DirectoryCapability] = &[DirectoryCapability::Read];
    const WRITE: &[DirectoryCapability] = &[DirectoryCapability::Write];
    const ALLOW_FIXTURE: &[(DirectoryRuleEffect, &[&str])] =
        &[(DirectoryRuleEffect::Allow, &["build"])];
    const DENY_AFTER_ALLOW: &[(DirectoryRuleEffect, &[&str])] = &[
        (DirectoryRuleEffect::Allow, &["build"]),
        (DirectoryRuleEffect::Deny, &["build"]),
    ];

    fn run(program: &str, argv: &[&str], approval: DirectoryApproval) -> DirectoryOperation {
        DirectoryOperation::Exec {
            within: true,
            enforced_boundary: true,
            approval,
            command: DirectoryCommand::new(program.into(), args(argv)).unwrap(),
        }
    }

    fn ask(grant: Grant, operation: fn() -> DirectoryOperation) -> Ask {
        ask_as(PEER, grant, operation)
    }

    fn ask_as(
        subject: DirectorySubjectKind,
        grant: Grant,
        operation: fn() -> DirectoryOperation,
    ) -> Ask {
        Ask {
            subject,
            grant,
            rules: &[],
            operation,
        }
    }

    fn rows() -> Vec<Row<Ask>> {
        let live = Grant::Live;
        vec![
            Row::new(
                "reads-inside-live-grant",
                ask(live(READ), || DirectoryOperation::Read { within: true }),
                Decision::Allow,
            ),
            Row::new(
                "nothing-read-outside",
                ask(live(READ), || DirectoryOperation::Read { within: false }),
                Decision::Deny,
            ),
            Row::new(
                "nothing-read-outside",
                ask(live(WRITE), || DirectoryOperation::Read { within: true }),
                Decision::Deny,
            ),
            Row::new(
                "nothing-read-outside",
                ask(Grant::Revoked, || DirectoryOperation::Read { within: true }),
                Decision::Deny,
            ),
            Row::new(
                "nothing-read-outside",
                ask(Grant::None, || DirectoryOperation::Read { within: true }),
                Decision::Deny,
            ),
            Row::new(
                "write-not-allowed-by-owner",
                ask(live(ALL), || DirectoryOperation::Write {
                    within: true,
                    approval: DirectoryApproval::not_asked(),
                }),
                Decision::Deny,
            ),
            Row::new(
                "owner-allowed-write",
                ask(live(WRITE), || write(true, true)),
                Decision::Allow,
            ),
            Row::new(
                "write-not-allowed-by-owner",
                ask(live(WRITE), || write(true, false)),
                Decision::Deny,
            ),
            Row::new(
                "write-not-allowed-by-owner",
                ask(live(WRITE), || DirectoryOperation::Write {
                    within: true,
                    approval: allowed_by(false),
                }),
                Decision::Deny,
            ),
            Row::new(
                "write-not-allowed-by-owner",
                ask(live(WRITE), || DirectoryOperation::Write {
                    within: true,
                    approval: DirectoryApproval {
                        answer: "denied",
                        ..allowed_by(true)
                    },
                }),
                Decision::Deny,
            ),
            Row::new(
                "write-not-allowed-by-owner",
                ask(live(READ), || write(true, true)),
                Decision::Deny,
            ),
            Row::new(
                "write-not-allowed-by-owner",
                ask(live(WRITE), || write(false, true)),
                Decision::Deny,
            ),
            Row::new(
                "exec-without-boundary-refused",
                Ask {
                    subject: PEER,
                    grant: live(ALL),
                    rules: ALLOW_FIXTURE,
                    operation: || exec(true, false, &["build"]),
                },
                Decision::Deny,
            ),
            Row::new(
                "exec-with-boundary-follows-rules",
                Ask {
                    subject: PEER,
                    grant: live(ALL),
                    rules: ALLOW_FIXTURE,
                    operation: || exec(true, true, &["build"]),
                },
                Decision::Allow,
            ),
            Row::new(
                "exec-with-boundary-follows-rules",
                ask(live(ALL), || exec(true, true, &["build"])),
                Decision::Deny,
            ),
            Row::new(
                "exec-with-boundary-follows-rules",
                Ask {
                    subject: PEER,
                    grant: live(ALL),
                    rules: DENY_AFTER_ALLOW,
                    operation: || exec(true, true, &["build"]),
                },
                Decision::Deny,
            ),
            Row::new(
                "exec-with-boundary-follows-rules",
                Ask {
                    subject: PEER,
                    grant: live(ALL),
                    rules: ALLOW_FIXTURE,
                    operation: || DirectoryOperation::Exec {
                        within: true,
                        enforced_boundary: true,
                        approval: allowed_by(false),
                        command: DirectoryCommand::new("fixture".into(), args(&["build"])).unwrap(),
                    },
                },
                Decision::Deny,
            ),
            Row::new(
                "exec-with-boundary-follows-rules",
                Ask {
                    subject: PEER,
                    grant: live(ALL),
                    rules: ALLOW_FIXTURE,
                    operation: || exec(false, true, &["build"]),
                },
                Decision::Deny,
            ),
            Row::new(
                "exec-with-boundary-follows-rules",
                Ask {
                    subject: PEER,
                    grant: live(ALL),
                    rules: ALLOW_FIXTURE,
                    operation: || run("other", &["build"], allowed_by(true)),
                },
                Decision::Deny,
            ),
            Row::new(
                "exec-with-boundary-follows-rules",
                Ask {
                    subject: PEER,
                    grant: live(ALL),
                    rules: ALLOW_FIXTURE,
                    operation: || exec(true, true, &["test"]),
                },
                Decision::Deny,
            ),
            Row::new(
                "exec-with-boundary-follows-rules",
                Ask {
                    subject: PEER,
                    grant: live(ALL),
                    rules: ALLOW_FIXTURE,
                    operation: || exec(true, true, &["build", "again"]),
                },
                Decision::Deny,
            ),
            Row::new(
                "exec-with-boundary-follows-rules",
                Ask {
                    subject: PEER,
                    grant: live(ALL),
                    rules: ALLOW_FIXTURE,
                    operation: || {
                        run(
                            "fixture",
                            &["build"],
                            DirectoryApproval {
                                answer: "denied",
                                ..allowed_by(true)
                            },
                        )
                    },
                },
                Decision::Deny,
            ),
            Row::new(
                "exec-with-boundary-follows-rules",
                Ask {
                    subject: PEER,
                    grant: live(READ),
                    rules: ALLOW_FIXTURE,
                    operation: || exec(true, true, &["build"]),
                },
                Decision::Deny,
            ),
            Row::new(
                "owner-lists",
                ask(Grant::None, || manage("list", false, false, false)),
                Decision::Allow,
            ),
            Row::new(
                "owner-shares-own-active-pairing",
                ask(Grant::None, || manage("share", false, true, true)),
                Decision::Allow,
            ),
            Row::new(
                "owner-revokes-ended-pairing",
                ask(Grant::None, || manage("revoke", false, true, false)),
                Decision::Allow,
            ),
            Row::new(
                "not-own-pairing-refused",
                ask(Grant::None, || manage("share", false, true, false)),
                Decision::Deny,
            ),
            Row::new(
                "not-own-pairing-refused",
                ask(Grant::None, || manage("share", false, false, true)),
                Decision::Deny,
            ),
            Row::new(
                "not-own-pairing-refused",
                ask(Grant::None, || manage("revoke", false, false, true)),
                Decision::Deny,
            ),
            Row::new(
                "paired-session-manages-nothing",
                ask(Grant::None, || manage("list", true, true, true)),
                Decision::Deny,
            ),
            Row::new(
                "paired-session-manages-nothing",
                ask(Grant::None, || manage("revoke", true, true, true)),
                Decision::Deny,
            ),
            Row::new(
                "a-project-writes-in-its-linked-folder",
                ask_as(PROJECT, live(WRITE), || write(true, false)),
                Decision::Allow,
            ),
            Row::new(
                "a-project-writes-in-its-linked-folder",
                ask_as(PROJECT, live(READ), || DirectoryOperation::Read {
                    within: true,
                }),
                Decision::Allow,
            ),
            Row::new(
                "a-project-writes-nowhere-else",
                ask_as(PROJECT, live(WRITE), || write(false, false)),
                Decision::Deny,
            ),
            Row::new(
                "a-project-writes-nowhere-else",
                ask_as(PROJECT, live(WRITE), || DirectoryOperation::Read {
                    within: true,
                }),
                Decision::Deny,
            ),
            Row::new(
                "a-project-writes-nowhere-else",
                ask_as(PROJECT, live(READ), || write(true, false)),
                Decision::Deny,
            ),
            Row::new(
                "a-project-writes-nowhere-else",
                ask_as(PROJECT, Grant::Revoked, || write(true, false)),
                Decision::Deny,
            ),
            Row::new(
                "a-project-writes-nowhere-else",
                ask_as(PROJECT, live(ALL), || exec(true, false, &["build"])),
                Decision::Deny,
            ),
            Row::new(
                "a-project-asks-for-a-folder",
                ask_as(PROJECT, Grant::None, || manage("ask", true, false, false)),
                Decision::Allow,
            ),
            Row::new(
                "only-a-project-asks",
                ask_as(PEER, Grant::None, || manage("ask", true, false, false)),
                Decision::Deny,
            ),
            Row::new(
                "only-a-project-asks",
                ask_as(PROJECT, Grant::None, || manage("share", true, true, true)),
                Decision::Deny,
            ),
            Row::new(
                "unbounded-tool-refused",
                ask(live(ALL), || DirectoryOperation::Tool),
                Decision::Deny,
            ),
        ]
    }

    fn decide(bundle: &DirectoryBundle, row: &Row<Ask>) -> Decision {
        let ask = &row.request;
        let rules = ask
            .rules
            .iter()
            .map(|(effect, argv)| rule(*effect, argv))
            .collect();
        let constraint = match ask.grant {
            Grant::None => None,
            Grant::Revoked => Some(DirectoryConstraint::Revoked { revision: 2 }),
            Grant::Live(values) => Some(live(values, rules)),
        };
        match bundle.evaluate(ask.subject, constraint.as_ref(), &(ask.operation)()) {
            Ok(DirectoryPolicyAnswer::Permit { .. }) => Decision::Allow,
            Ok(DirectoryPolicyAnswer::Deny(_)) => Decision::Deny,
            Err(error) => panic!("{} was not evaluated: {error:?}", row.name),
        }
    }

    fn holds(scenario: &str) {
        let bundle = DirectoryBundle::from_sources(SCHEMA, POLICY).unwrap();
        nessa_policy_table::assert_scenario(&bundle, &rows(), scenario, decide);
    }

    #[test]
    fn spec_dirgrant_001_reads_inside_live_grant() {
        holds("reads-inside-live-grant");
    }

    #[test]
    fn spec_dirgrant_001_nothing_read_outside() {
        holds("nothing-read-outside");
    }

    #[test]
    fn spec_dirgrant_002_owner_allowed_write() {
        holds("owner-allowed-write");
    }

    #[test]
    fn spec_dirgrant_002_write_not_allowed_by_owner() {
        holds("write-not-allowed-by-owner");
    }

    #[test]
    fn spec_dirgrant_003_exec_without_boundary_refused() {
        holds("exec-without-boundary-refused");
    }

    #[test]
    fn spec_dirgrant_003_exec_with_boundary_follows_rules() {
        holds("exec-with-boundary-follows-rules");
    }

    #[test]
    fn spec_dirgrant_004_owner_lists() {
        holds("owner-lists");
    }

    #[test]
    fn spec_dirgrant_004_owner_shares_own_active_pairing() {
        holds("owner-shares-own-active-pairing");
    }

    #[test]
    fn spec_dirgrant_004_owner_revokes_ended_pairing() {
        holds("owner-revokes-ended-pairing");
    }

    #[test]
    fn spec_dirgrant_004_paired_session_manages_nothing() {
        holds("paired-session-manages-nothing");
    }

    #[test]
    fn spec_dirgrant_004_not_own_pairing_refused() {
        holds("not-own-pairing-refused");
    }

    #[test]
    fn spec_dirgrant_005_unbounded_tool_refused() {
        holds("unbounded-tool-refused");
    }

    #[test]
    fn spec_folderlink_003_a_project_writes_in_its_linked_folder() {
        holds("a-project-writes-in-its-linked-folder");
    }

    #[test]
    fn spec_folderlink_003_a_project_writes_nowhere_else() {
        holds("a-project-writes-nowhere-else");
    }

    #[test]
    fn spec_folderlink_003_a_project_asks_for_a_folder() {
        holds("a-project-asks-for-a-folder");
    }

    #[test]
    fn spec_folderlink_003_only_a_project_asks() {
        holds("only-a-project-asks");
    }

    #[test]
    fn every_directory_policy_mutant_breaks_a_row() {
        nessa_policy_table::check(
            POLICY,
            |policy| DirectoryBundle::from_sources(SCHEMA, policy),
            &rows(),
            decide,
        )
        .assert_every_policy_caught(&[]);
    }
}
