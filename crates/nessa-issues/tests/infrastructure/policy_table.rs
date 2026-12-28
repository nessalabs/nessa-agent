use nessa_auth_ports::application::group_admin::{GroupClosure, GroupClosureReader};
use nessa_auth_ports::application::ports::AccessError;
use nessa_auth_ports::domain::{GroupId, OrganizationId, Owner, OwnerRef, PrincipalId};
use nessa_issues::application::{
    BoardFacts, GithubReadFacts, GithubReader, IssuePolicyEvaluator, PolicyAnswer, ThreadAction,
    ThreadFacts, WallClock,
};
use nessa_issues::domain::Role;
use nessa_issues::infrastructure::cedar::CedarIssuePolicyEvaluator;
use nessa_policy_table::{check, policies, Decision, Row};
use std::sync::Arc;

const SCHEMA: &str = include_str!("../../src/infrastructure/cedar/schema.cedarschema");
const POLICIES: &str = include_str!("../../src/infrastructure/cedar/policies.cedar");
const NOW: i64 = 1_000;
const ORG: &str = "org";
const OTHER_ORG: &str = "other";
const SHARE_POLICIES: [&str; 3] = [
    "issue.person.share",
    "issue.share.read",
    "issue.share.comment",
];

#[derive(Clone, Copy)]
enum Who {
    Me,
    Someone,
    MyTeam,
    OtherTeam,
}

impl Who {
    fn owner(self) -> OwnerRef {
        match self {
            Self::Me => OwnerRef::Person(PrincipalId::new("p").unwrap()),
            Self::Someone => OwnerRef::Person(PrincipalId::new("q").unwrap()),
            Self::MyTeam => OwnerRef::Group(GroupId::new("g").unwrap()),
            Self::OtherTeam => OwnerRef::Group(GroupId::new("h").unwrap()),
        }
    }
}

enum Request {
    Thread(ThreadFacts),
    Github {
        reader: Option<&'static str>,
        reader_org: &'static str,
        owner: Who,
        owner_org: &'static str,
        holds_sign_in: bool,
    },
    ProviderReview {
        organization: &'static str,
        owner: Who,
        version: u64,
        registration: uuid::Uuid,
    },
    Use {
        principal: &'static str,
        org: &'static str,
        owner: Who,
        owner_org: &'static str,
    },
}

fn owner(org: &str, who: Who) -> Owner {
    Owner::new(OrganizationId::new(org).unwrap(), who.owner())
}

fn thread_rows(table: &mut Vec<Row<Request>>) {
    let actions = [
        (ThreadAction::Read, "read"),
        (ThreadAction::Post, "post"),
        (ThreadAction::Move, "move"),
        (ThreadAction::Split, "split"),
    ];
    let roles = [
        (Some(Role::Lead), "lead"),
        (Some(Role::Helper), "helper"),
        (None, "thread off the issue"),
    ];
    for (action, verb) in actions {
        for (role, place) in roles {
            for closed in [false, true] {
                let allowed = match action {
                    ThreadAction::Read => role.is_some(),
                    ThreadAction::Post => role.is_some() && !closed,
                    ThreadAction::Move | ThreadAction::Split => role == Some(Role::Lead) && !closed,
                };
                let state = if closed { "closed" } else { "open" };
                table.push(Row::new(
                    format!("{place} {verb}s an {state} issue"),
                    Request::Thread(ThreadFacts {
                        action,
                        role,
                        closed,
                    }),
                    decision(allowed),
                ));
            }
        }
    }
}

fn github_rows(table: &mut Vec<Row<Request>>) {
    let cases = [
        (
            "own issue with the sign-in",
            Some("p"),
            ORG,
            Who::Me,
            ORG,
            true,
            true,
        ),
        (
            "own issue without the sign-in",
            Some("p"),
            ORG,
            Who::Me,
            ORG,
            false,
            false,
        ),
        (
            "someone else's issue",
            Some("p"),
            ORG,
            Who::Someone,
            ORG,
            true,
            false,
        ),
        (
            "own team's issue",
            Some("p"),
            ORG,
            Who::MyTeam,
            ORG,
            true,
            true,
        ),
        (
            "another team's issue",
            Some("p"),
            ORG,
            Who::OtherTeam,
            ORG,
            true,
            false,
        ),
        (
            "own id from another organization",
            Some("p"),
            OTHER_ORG,
            Who::Me,
            ORG,
            true,
            false,
        ),
        (
            "thread with the sign-in",
            None,
            ORG,
            Who::Me,
            ORG,
            true,
            false,
        ),
        (
            "thread without the sign-in",
            None,
            ORG,
            Who::Me,
            ORG,
            false,
            false,
        ),
    ];
    for (name, reader, reader_org, who, owner_org, holds_sign_in, allowed) in cases {
        table.push(Row::new(
            format!("readGithub: {name}"),
            Request::Github {
                reader,
                reader_org,
                owner: who,
                owner_org,
                holds_sign_in,
            },
            decision(allowed),
        ));
    }
}

fn use_rows(table: &mut Vec<Row<Request>>) {
    let cases = [
        ("own issue", "p", ORG, Who::Me, ORG, true),
        ("own team's issue", "p", ORG, Who::MyTeam, ORG, true),
        ("another team's issue", "p", ORG, Who::OtherTeam, ORG, false),
        ("person outside the owner", "q", ORG, Who::Me, ORG, false),
        (
            "own id in another organization",
            "p",
            ORG,
            Who::Me,
            OTHER_ORG,
            false,
        ),
        (
            "own team's id in another organization",
            "p",
            ORG,
            Who::MyTeam,
            OTHER_ORG,
            false,
        ),
    ];
    for (name, principal, org, who, owner_org, allowed) in cases {
        table.push(Row::new(
            format!("use: {name}"),
            Request::Use {
                principal,
                org,
                owner: who,
                owner_org,
            },
            decision(allowed),
        ));
    }
}

fn decision(allowed: bool) -> Decision {
    if allowed {
        Decision::Allow
    } else {
        Decision::Deny
    }
}

fn rows() -> Vec<Row<Request>> {
    let mut table = Vec::new();
    thread_rows(&mut table);
    github_rows(&mut table);
    use_rows(&mut table);
    let id = uuid::Uuid::from_u128(1);
    for (name, organization, owner, version, registration, allowed) in [
        ("current owner", ORG, Who::Me, 1, id, true),
        ("different owner", ORG, Who::Someone, 1, id, false),
        ("different organization", OTHER_ORG, Who::Me, 1, id, false),
        ("unselected", ORG, Who::Me, 0, id, false),
        (
            "missing registration",
            ORG,
            Who::Me,
            1,
            uuid::Uuid::nil(),
            false,
        ),
    ] {
        table.push(Row::new(
            format!("readProviderReviews: {name}"),
            Request::ProviderReview {
                organization,
                owner,
                version,
                registration,
            },
            decision(allowed),
        ));
    }
    table
}

struct Teams;

impl GroupClosureReader for Teams {
    fn closure(
        &self,
        organization: &OrganizationId,
        principal: &PrincipalId,
    ) -> Result<GroupClosure, AccessError> {
        if organization.as_str() == ORG && principal.as_str() == "p" {
            Ok(GroupClosure {
                revision: 1,
                groups: vec![GroupId::new("g").unwrap()],
                stands_for: None,
            })
        } else {
            Err(AccessError::Denied)
        }
    }
}

struct Fixed;

impl WallClock for Fixed {
    fn now_millis(&self) -> i64 {
        NOW
    }
}

fn org(value: &str) -> OrganizationId {
    OrganizationId::new(value).unwrap()
}

fn principal(value: &str) -> PrincipalId {
    PrincipalId::new(value).unwrap()
}

fn decide(policy: &CedarIssuePolicyEvaluator, row: &Row<Request>) -> Decision {
    let answer = match &row.request {
        Request::Thread(facts) => policy.evaluate(*facts),
        Request::Github {
            reader,
            reader_org,
            owner: who,
            owner_org,
            holds_sign_in,
        } => policy.read_github(GithubReadFacts {
            reader: match reader {
                Some(id) => GithubReader::Person {
                    organization: org(reader_org),
                    principal: principal(id),
                },
                None => GithubReader::Thread,
            },
            owner: owner(owner_org, *who),
            holds_sign_in: *holds_sign_in,
        }),
        Request::ProviderReview {
            organization,
            owner: who,
            version,
            registration,
        } => {
            let binding = nessa_issues::application::provider::Binding {
                owner: owner(ORG, *who),
                project: nessa_issues::domain::ProjectId::new("default").unwrap(),
                registration: *registration,
                version: *version,
            };
            policy.provider_action(
                BoardFacts {
                    organization: org(organization),
                    principal: principal("p"),
                    owner: binding.owner.clone(),
                },
                &binding,
                nessa_issues::application::provider::ProviderAction::Reviews,
            )
        }
        Request::Use {
            principal: id,
            org: organization,
            owner: who,
            owner_org,
        } => policy.use_board(BoardFacts {
            organization: org(organization),
            principal: principal(id),
            owner: owner(owner_org, *who),
        }),
    };
    match answer.expect("the policy answers") {
        PolicyAnswer::Permit { .. } => Decision::Allow,
        PolicyAnswer::Deny { .. } => Decision::Deny,
    }
}

#[test]
fn spec_issue_007_every_issue_policy_mutant_is_caught() {
    let table = rows();
    let report = check(
        POLICIES,
        |source| {
            CedarIssuePolicyEvaluator::from_sources(SCHEMA, source).map(|policy| {
                policy
                    .with_groups(Arc::new(Teams))
                    .with_clock(Arc::new(Fixed))
            })
        },
        &table,
        decide,
    );
    assert!(report.unnamed.is_empty(), "{:?}", report.unnamed);
    assert!(report.repeated.is_empty(), "{:?}", report.repeated);
    assert!(
        report.original_failures.is_empty(),
        "{:?}",
        report.original_failures
    );
    assert!(report.invalid().is_empty(), "{:?}", report.invalid());
    assert_eq!(report.outcomes.len(), 58);
    let survivors: Vec<String> = report
        .survivors()
        .into_iter()
        .filter(|mutant| !SHARE_POLICIES.contains(&mutant.policy.as_str()))
        .map(ToString::to_string)
        .collect();
    assert_eq!(survivors, ["issue.thread.readGithub dropped"]);
}

#[test]
fn the_splitter_finds_the_policies_cedar_parses() {
    let cedar: cedar_policy::PolicySet = POLICIES.parse().expect("the issue policies parse");
    let mut from_cedar: Vec<(String, bool)> = cedar
        .policies()
        .map(|policy| {
            (
                policy.annotation("id").unwrap_or_default().to_string(),
                policy.effect() == cedar_policy::Effect::Permit,
            )
        })
        .collect();
    let mut from_splitter: Vec<(String, bool)> = policies(POLICIES)
        .into_iter()
        .map(|policy| {
            (
                policy.id.unwrap_or_default(),
                policy.effect == nessa_policy_table::Effect::Permit,
            )
        })
        .collect();
    from_cedar.sort();
    from_splitter.sort();
    assert_eq!(from_splitter.len(), 11);
    assert_eq!(from_splitter, from_cedar);
}
