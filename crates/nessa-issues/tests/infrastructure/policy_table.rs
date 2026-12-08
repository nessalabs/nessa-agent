use nessa_auth::application::group_admin::{GroupClosure, GroupClosureReader};
use nessa_auth::application::ports::AccessError;
use nessa_auth::application::resource_shares::{
    ShareRole, ShareRow, ShareRows, SharedKind, SharedResource,
};
use nessa_auth::domain::{GroupId, OrganizationId, Owner, OwnerRef, PrincipalId};
use nessa_issues::application::{
    BoardFacts, GithubReadFacts, GithubReader, IssuePolicyEvaluator, PolicyAnswer, SharedAction,
    SharedFacts, ThreadAction, ThreadFacts, WallClock,
};
use nessa_issues::domain::{IssueId, ProjectId, Role};
use nessa_issues::infrastructure::cedar::CedarIssuePolicyEvaluator;
use nessa_policy_table::{check, policies, Decision, Row};
use std::sync::Arc;

const SCHEMA: &str = include_str!("../../src/infrastructure/cedar/schema.cedarschema");
const POLICIES: &str = include_str!("../../src/infrastructure/cedar/policies.cedar");
const NOW: i64 = 1_000;
const ORG: &str = "org";
const OTHER_ORG: &str = "other";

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

#[derive(Clone, Copy)]
enum Ends {
    Never,
    Passed,
    Now,
    Ahead,
}

#[derive(Clone, Copy)]
struct Grant {
    subject: Who,
    role: ShareRole,
    ends: Ends,
}

impl Grant {
    fn stored(self) -> ShareRow {
        ShareRow {
            subject: self.subject.owner(),
            role: self.role,
            ends_at_ms: match self.ends {
                Ends::Never => None,
                Ends::Passed => Some(u64::try_from(NOW - 1).unwrap()),
                Ends::Now => Some(u64::try_from(NOW).unwrap()),
                Ends::Ahead => Some(u64::try_from(NOW + 1).unwrap()),
            },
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
    Use {
        principal: &'static str,
        org: &'static str,
        owner: Who,
        owner_org: &'static str,
    },
    Share {
        principal: &'static str,
        owner: Who,
        owner_org: &'static str,
        grantee: Option<Who>,
    },
    Shared {
        key: usize,
        owner: Who,
        owner_org: &'static str,
        on_issue: Option<Grant>,
        on_project: Option<Grant>,
        names_issue: bool,
        action: SharedAction,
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

fn share_rows(table: &mut Vec<Row<Request>>) {
    let cases = [
        (
            "own issue with someone",
            "p",
            Who::Me,
            ORG,
            Some(Who::Someone),
            true,
        ),
        (
            "own issue with themselves",
            "p",
            Who::Me,
            ORG,
            Some(Who::Me),
            false,
        ),
        ("own issue naming nobody", "p", Who::Me, ORG, None, true),
        (
            "own issue with another team",
            "p",
            Who::Me,
            ORG,
            Some(Who::OtherTeam),
            true,
        ),
        (
            "own team's issue with someone",
            "p",
            Who::MyTeam,
            ORG,
            Some(Who::Someone),
            true,
        ),
        (
            "another team's issue",
            "p",
            Who::OtherTeam,
            ORG,
            Some(Who::Someone),
            false,
        ),
        (
            "someone else's issue",
            "q",
            Who::Me,
            ORG,
            Some(Who::Someone),
            false,
        ),
        (
            "own id in another organization",
            "p",
            Who::Me,
            OTHER_ORG,
            None,
            false,
        ),
    ];
    for (name, principal, who, owner_org, grantee, allowed) in cases {
        table.push(Row::new(
            format!("share: {name}"),
            Request::Share {
                principal,
                owner: who,
                owner_org,
                grantee,
            },
            decision(allowed),
        ));
    }
}

fn grant(subject: Who, role: ShareRole, ends: Ends) -> Option<Grant> {
    Some(Grant {
        subject,
        role,
        ends,
    })
}

fn shared_rows(table: &mut Vec<Row<Request>>) {
    use Ends::{Ahead, Never, Now, Passed};
    use ShareRole as R;
    use SharedAction::{Comment, Read};
    use Who::{Me, MyTeam, OtherTeam, Someone};
    let cases = [
        (
            "read through an issue share to them",
            Read,
            grant(Me, R::Read, Never),
            None,
            true,
            Someone,
            ORG,
            true,
        ),
        (
            "read through a project share to them",
            Read,
            None,
            grant(Me, R::Read, Never),
            false,
            Someone,
            ORG,
            true,
        ),
        (
            "read through a share to their team",
            Read,
            grant(MyTeam, R::Read, Never),
            None,
            true,
            Someone,
            ORG,
            true,
        ),
        (
            "read through a share to another team",
            Read,
            grant(OtherTeam, R::Read, Never),
            None,
            true,
            Someone,
            ORG,
            false,
        ),
        (
            "read through a share to someone else",
            Read,
            grant(Someone, R::Read, Never),
            None,
            true,
            Someone,
            ORG,
            false,
        ),
        (
            "read through an ended share",
            Read,
            grant(Me, R::Read, Passed),
            None,
            true,
            Someone,
            ORG,
            false,
        ),
        (
            "read through a share ending now",
            Read,
            grant(Me, R::Read, Now),
            None,
            true,
            Someone,
            ORG,
            false,
        ),
        (
            "read through a share ending ahead",
            Read,
            grant(Me, R::Read, Ahead),
            None,
            true,
            Someone,
            ORG,
            true,
        ),
        (
            "read through an issue share when no issue is named",
            Read,
            grant(Me, R::Read, Never),
            None,
            false,
            Someone,
            ORG,
            false,
        ),
        (
            "read through a share on an issue owned elsewhere",
            Read,
            grant(Me, R::Read, Never),
            None,
            true,
            Someone,
            OTHER_ORG,
            false,
        ),
        (
            "comment through a read share",
            Comment,
            grant(Me, R::Read, Never),
            None,
            true,
            Someone,
            ORG,
            false,
        ),
        (
            "comment through a comment share",
            Comment,
            grant(Me, R::Comment, Never),
            None,
            true,
            Someone,
            ORG,
            true,
        ),
        (
            "comment through a use share",
            Comment,
            None,
            grant(Me, R::Use, Never),
            false,
            Someone,
            ORG,
            true,
        ),
        (
            "comment through a team's comment share",
            Comment,
            None,
            grant(MyTeam, R::Comment, Ahead),
            false,
            Someone,
            ORG,
            true,
        ),
        (
            "comment through a share to someone else",
            Comment,
            grant(Someone, R::Comment, Never),
            None,
            true,
            Someone,
            ORG,
            false,
        ),
        (
            "comment through an ended comment share",
            Comment,
            grant(Me, R::Comment, Passed),
            None,
            true,
            Someone,
            ORG,
            false,
        ),
        (
            "comment on an issue owned elsewhere",
            Comment,
            grant(Me, R::Comment, Never),
            None,
            true,
            Someone,
            OTHER_ORG,
            false,
        ),
    ];
    for (key, (name, action, on_issue, on_project, names_issue, who, owner_org, allowed)) in
        cases.into_iter().enumerate()
    {
        table.push(Row::new(
            format!("shared: {name}"),
            Request::Shared {
                key,
                owner: who,
                owner_org,
                on_issue,
                on_project,
                names_issue,
                action,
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
    share_rows(&mut table);
    shared_rows(&mut table);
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
            })
        } else {
            Err(AccessError::Denied)
        }
    }
}

struct Stored(Vec<(SharedKind, String, ShareRow)>);

impl ShareRows for Stored {
    fn reaching(
        &self,
        _: &OrganizationId,
        resource: SharedResource<'_>,
    ) -> Result<Vec<ShareRow>, AccessError> {
        Ok(self
            .0
            .iter()
            .filter(|(kind, id, _)| *kind == resource.kind && id == resource.id)
            .map(|(_, _, row)| row.clone())
            .collect())
    }
}

fn issue_id(key: usize) -> String {
    format!("iss_{key}")
}

fn project_id(key: usize) -> String {
    format!("ch_{key}")
}

fn stored(rows: &[Row<Request>]) -> Stored {
    let mut found = Vec::new();
    for row in rows {
        if let Request::Shared {
            key,
            on_issue,
            on_project,
            ..
        } = &row.request
        {
            if let Some(grant) = on_issue {
                found.push((SharedKind::Issue, issue_id(*key), grant.stored()));
            }
            if let Some(grant) = on_project {
                found.push((SharedKind::Channel, project_id(*key), grant.stored()));
            }
        }
    }
    Stored(found)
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
        Request::Share {
            principal: id,
            owner: who,
            owner_org,
            grantee,
        } => {
            let grantee = grantee.map(Who::owner);
            policy.share(
                BoardFacts {
                    organization: org(ORG),
                    principal: principal(id),
                    owner: owner(owner_org, *who),
                },
                grantee.as_ref(),
            )
        }
        Request::Shared {
            key,
            owner: who,
            owner_org,
            names_issue,
            action,
            ..
        } => policy.use_shared(SharedFacts {
            organization: org(ORG),
            principal: principal("p"),
            owner: owner(owner_org, *who),
            project: ProjectId::new(&project_id(*key)).unwrap(),
            issue: names_issue.then(|| IssueId::new(&issue_id(*key)).unwrap()),
            action: *action,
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
    let shares = Arc::new(stored(&table));
    let report = check(
        POLICIES,
        |source| {
            CedarIssuePolicyEvaluator::from_sources(SCHEMA, source).map(|policy| {
                policy
                    .with_groups(Arc::new(Teams))
                    .with_shares(shares.clone())
                    .with_clock(Arc::new(Fixed))
            })
        },
        &table,
        decide,
    );
    assert!(report.unnamed.is_empty(), "{:?}", report.unnamed);
    assert!(
        report.original_failures.is_empty(),
        "{:?}",
        report.original_failures
    );
    assert!(report.invalid().is_empty(), "{:?}", report.invalid());
    assert_eq!(report.outcomes.len(), 29);
    let survivors: Vec<String> = report.survivors().iter().map(ToString::to_string).collect();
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
    assert_eq!(from_splitter.len(), 10);
    assert_eq!(from_splitter, from_cedar);
}
