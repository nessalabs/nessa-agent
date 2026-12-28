use super::*;
use crate::domain::{IssueId, ProjectId};
use nessa_auth_ports::application::group_admin::GroupClosure;
use nessa_auth_ports::application::resource_shares::ShareRole;
use nessa_auth_ports::domain::GroupId;
use nessa_policy_table::Change;

const NOW: i64 = 1_000;
const ISSUE: &str = "iss_shared";
const PROJECT: &str = "ch_shared";
const SHARE_POLICIES: [&str; 3] = [
    "issue.person.share",
    "issue.share.read",
    "issue.share.comment",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Subject {
    Me,
    Someone,
    MyTeam,
    OtherTeam,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ends {
    Never,
    Passed,
    Now,
    Ahead,
}

#[derive(Clone, Copy, Debug)]
struct Row {
    subject: Subject,
    role: ShareRole,
    ends: Ends,
}

impl Row {
    fn stored(self) -> ShareRow {
        ShareRow {
            subject: match self.subject {
                Subject::Me => OwnerRef::Person(PrincipalId::new("p").unwrap()),
                Subject::Someone => OwnerRef::Person(PrincipalId::new("q").unwrap()),
                Subject::MyTeam => OwnerRef::Group(GroupId::new("g").unwrap()),
                Subject::OtherTeam => OwnerRef::Group(GroupId::new("h").unwrap()),
            },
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

#[derive(Clone, Copy, Debug)]
struct Case {
    on_issue: Option<Row>,
    on_project: Option<Row>,
    names_issue: bool,
    action: SharedAction,
    in_team: bool,
    owner_elsewhere: bool,
    owned_by_team: bool,
}

fn expected(case: &Case) -> bool {
    let counts = |row: &Row| {
        let names = match row.subject {
            Subject::Me => true,
            Subject::MyTeam => case.in_team,
            Subject::Someone | Subject::OtherTeam => false,
        };
        let gives = match case.action {
            SharedAction::Read => true,
            SharedAction::Comment => row.role != ShareRole::Read,
        };
        let live = matches!(row.ends, Ends::Never | Ends::Ahead);
        names && gives && live
    };
    !case.owner_elsewhere
        && (case
            .on_issue
            .filter(|_| case.names_issue)
            .iter()
            .any(counts)
            || case.on_project.iter().any(counts))
}

#[derive(Default)]
struct Rows(Vec<(SharedKind, &'static str, ShareRow)>);

impl ShareRows for Rows {
    fn reaching(
        &self,
        _: &OrganizationId,
        resource: SharedResource<'_>,
    ) -> Result<Vec<ShareRow>, AccessError> {
        Ok(self
            .0
            .iter()
            .filter(|(kind, id, _)| *kind == resource.kind && *id == resource.id)
            .map(|(_, _, row)| row.clone())
            .collect())
    }
}

struct Teams(bool);

impl GroupClosureReader for Teams {
    fn closure(&self, _: &OrganizationId, _: &PrincipalId) -> Result<GroupClosure, AccessError> {
        if self.0 {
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

#[derive(Default)]
struct Scene {
    rows: std::sync::Mutex<Rows>,
    in_team: std::sync::atomic::AtomicBool,
}

impl ShareRows for Scene {
    fn reaching(
        &self,
        organization: &OrganizationId,
        resource: SharedResource<'_>,
    ) -> Result<Vec<ShareRow>, AccessError> {
        self.rows.lock().unwrap().reaching(organization, resource)
    }
}

impl GroupClosureReader for Scene {
    fn closure(
        &self,
        organization: &OrganizationId,
        principal: &PrincipalId,
    ) -> Result<GroupClosure, AccessError> {
        Teams(self.in_team.load(std::sync::atomic::Ordering::SeqCst))
            .closure(organization, principal)
    }
}

struct Fixed;

impl WallClock for Fixed {
    fn now_millis(&self) -> i64 {
        NOW
    }
}

fn rows() -> Vec<Option<Row>> {
    let mut all = vec![None];
    for subject in [
        Subject::Me,
        Subject::Someone,
        Subject::MyTeam,
        Subject::OtherTeam,
    ] {
        for role in [ShareRole::Read, ShareRole::Comment, ShareRole::Use] {
            for ends in [Ends::Never, Ends::Passed, Ends::Now, Ends::Ahead] {
                all.push(Some(Row {
                    subject,
                    role,
                    ends,
                }));
            }
        }
    }
    all
}

fn cases() -> Vec<Case> {
    let rows = rows();
    let mut all = Vec::new();
    for on_issue in &rows {
        for on_project in &rows {
            for names_issue in [true, false] {
                for action in [SharedAction::Read, SharedAction::Comment] {
                    for in_team in [true, false] {
                        for (owner_elsewhere, owned_by_team) in
                            [(false, false), (false, true), (true, false)]
                        {
                            all.push(Case {
                                on_issue: *on_issue,
                                on_project: *on_project,
                                names_issue,
                                action,
                                in_team,
                                owner_elsewhere,
                                owned_by_team,
                            });
                        }
                    }
                }
            }
        }
    }
    all
}

fn judge(policies: &str) -> impl Fn(&Case) -> bool {
    let scene = Arc::new(Scene::default());
    let policy =
        CedarIssuePolicyEvaluator::from_sources(include_str!("schema.cedarschema"), policies)
            .unwrap()
            .with_groups(scene.clone())
            .with_shares(scene.clone())
            .with_clock(Arc::new(Fixed));
    move |case: &Case| {
        let mut stored = Vec::new();
        if let Some(row) = case.on_issue {
            stored.push((SharedKind::Issue, ISSUE, row.stored()));
        }
        if let Some(row) = case.on_project {
            stored.push((SharedKind::Channel, PROJECT, row.stored()));
        }
        *scene.rows.lock().unwrap() = Rows(stored);
        scene
            .in_team
            .store(case.in_team, std::sync::atomic::Ordering::SeqCst);
        let owner_subject = if case.owned_by_team {
            OwnerRef::Group(GroupId::new("owners").unwrap())
        } else {
            OwnerRef::Person(PrincipalId::new("o").unwrap())
        };
        let organization = if case.owner_elsewhere { "other" } else { "org" };
        let answer = policy
            .use_shared(SharedFacts {
                organization: OrganizationId::new("org").unwrap(),
                principal: PrincipalId::new("p").unwrap(),
                owner: Owner::new(OrganizationId::new(organization).unwrap(), owner_subject),
                project: ProjectId::new(PROJECT).unwrap(),
                issue: case.names_issue.then(|| IssueId::new(ISSUE).unwrap()),
                action: case.action,
            })
            .unwrap();
        matches!(answer, PolicyAnswer::Permit { .. })
    }
}

fn first_wrong(policies: &str) -> Option<(Case, bool)> {
    let judge = judge(policies);
    cases().into_iter().find_map(|case| {
        let answered = judge(&case);
        (answered != expected(&case)).then_some((case, answered))
    })
}

#[test]
fn every_combination_of_share_rows_reaching_an_issue_is_decided_by_the_rule() {
    let policies = include_str!("policies.cedar");
    let cases = cases();
    assert!(cases.len() > 10_000);
    let allowed = cases.iter().filter(|case| expected(case)).count();
    assert!(allowed > 0 && allowed < cases.len());
    if let Some((case, answered)) = first_wrong(policies) {
        panic!(
            "Cedar answered {answered} where the rule says {}: {case:?}",
            expected(&case)
        );
    }
}

#[test]
fn each_condition_of_the_share_permits_is_needed() {
    let policies = include_str!("policies.cedar").replace("\r\n", "\n");
    let controls: [(&str, &str, &str); 6] = [
        (
            "anyone a share names reads",
            "principal in context.share.subject &&\n    context.share.capabilities.contains(\"read\")",
            "context.share.capabilities.contains(\"read\")",
        ),
        (
            "a read share comments",
            "context.share.capabilities.contains(\"comment\")",
            "context.share.capabilities.contains(\"read\")",
        ),
        (
            "an ended share still reads",
            "action == NessaIssues::Action::\"readShared\",\n    resource is NessaIssues::Issue\n)\nwhen {\n    principal in context.share.subject &&\n    context.share.capabilities.contains(\"read\") &&\n    principal.organization == resource.organization &&\n    (if context.share has endsAtMs then context.nowMs < context.share.endsAtMs else true)",
            "action == NessaIssues::Action::\"readShared\",\n    resource is NessaIssues::Issue\n)\nwhen {\n    principal in context.share.subject &&\n    context.share.capabilities.contains(\"read\") &&\n    principal.organization == resource.organization",
        ),
        (
            "a share still reaches at its end time",
            "(if context.share has endsAtMs then context.nowMs < context.share.endsAtMs else true)",
            "(if context.share has endsAtMs then context.nowMs <= context.share.endsAtMs else true)",
        ),
        (
            "a share reaches across organizations",
            "context.share.capabilities.contains(\"comment\") &&\n    principal.organization == resource.organization &&",
            "context.share.capabilities.contains(\"comment\") &&",
        ),
        (
            "a share with an end time never reaches",
            "(if context.share has endsAtMs then context.nowMs < context.share.endsAtMs else true)",
            "(if context.share has endsAtMs then false else true)",
        ),
    ];
    for (name, from, to) in controls {
        assert!(
            policies.contains(from),
            "control {name:?} no longer applies"
        );
        let mutated = policies.replacen(from, to, 1);
        assert!(
            first_wrong(&mutated).is_some(),
            "control {name:?}: a policy without that condition passed every case"
        );
    }
}

#[test]
fn rows_are_read_only_for_what_the_question_names() {
    struct Counting(std::sync::Mutex<Vec<(SharedKind, String)>>);
    impl ShareRows for Counting {
        fn reaching(
            &self,
            _: &OrganizationId,
            resource: SharedResource<'_>,
        ) -> Result<Vec<ShareRow>, AccessError> {
            self.0
                .lock()
                .unwrap()
                .push((resource.kind, resource.id.to_owned()));
            Ok(Vec::new())
        }
    }
    let counting = Arc::new(Counting(std::sync::Mutex::new(Vec::new())));
    let policy = CedarIssuePolicyEvaluator::new()
        .unwrap()
        .with_shares(counting.clone());
    let facts = |issue: Option<&str>| SharedFacts {
        organization: OrganizationId::new("org").unwrap(),
        principal: PrincipalId::new("p").unwrap(),
        owner: Owner::person(
            OrganizationId::new("org").unwrap(),
            PrincipalId::new("o").unwrap(),
        ),
        project: ProjectId::new(PROJECT).unwrap(),
        issue: issue.map(|id| IssueId::new(id).unwrap()),
        action: SharedAction::Read,
    };
    assert!(!matches!(
        policy.use_shared(facts(Some(ISSUE))).unwrap(),
        PolicyAnswer::Permit { .. }
    ));
    assert!(!matches!(
        policy.use_shared(facts(None)).unwrap(),
        PolicyAnswer::Permit { .. }
    ));
    assert_eq!(
        *counting.0.lock().unwrap(),
        vec![
            (SharedKind::Issue, ISSUE.to_owned()),
            (SharedKind::Channel, PROJECT.to_owned()),
            (SharedKind::Channel, PROJECT.to_owned()),
        ]
    );
}

#[test]
fn unreadable_rows_or_closure_are_unavailable_never_a_refusal() {
    struct Broken;
    impl ShareRows for Broken {
        fn reaching(
            &self,
            _: &OrganizationId,
            _: SharedResource<'_>,
        ) -> Result<Vec<ShareRow>, AccessError> {
            Err(AccessError::Unavailable)
        }
    }
    struct BrokenTeams;
    impl GroupClosureReader for BrokenTeams {
        fn closure(
            &self,
            _: &OrganizationId,
            _: &PrincipalId,
        ) -> Result<GroupClosure, AccessError> {
            Err(AccessError::Unavailable)
        }
    }
    let facts = SharedFacts {
        organization: OrganizationId::new("org").unwrap(),
        principal: PrincipalId::new("p").unwrap(),
        owner: Owner::person(
            OrganizationId::new("org").unwrap(),
            PrincipalId::new("o").unwrap(),
        ),
        project: ProjectId::new(PROJECT).unwrap(),
        issue: Some(IssueId::new(ISSUE).unwrap()),
        action: SharedAction::Read,
    };
    let broken_rows = CedarIssuePolicyEvaluator::new()
        .unwrap()
        .with_shares(Arc::new(Broken));
    assert_eq!(
        broken_rows.use_shared(facts.clone()),
        Err(PolicyUnavailable)
    );
    let team_row = Rows(vec![(
        SharedKind::Issue,
        ISSUE,
        Row {
            subject: Subject::MyTeam,
            role: ShareRole::Read,
            ends: Ends::Never,
        }
        .stored(),
    )]);
    let broken_teams = CedarIssuePolicyEvaluator::new()
        .unwrap()
        .with_groups(Arc::new(BrokenTeams))
        .with_shares(Arc::new(team_row));
    assert_eq!(broken_teams.use_shared(facts), Err(PolicyUnavailable));
}

fn share_grants_wrong(policies: &str) -> bool {
    let policy =
        CedarIssuePolicyEvaluator::from_sources(include_str!("schema.cedarschema"), policies)
            .unwrap()
            .with_groups(Arc::new(Teams(true)));
    let granting = |who: &str, owner: OwnerRef, organization: &str, grantee: Option<&OwnerRef>| {
        matches!(
            policy
                .share(
                    BoardFacts {
                        organization: OrganizationId::new("org").unwrap(),
                        principal: PrincipalId::new(who).unwrap(),
                        owner: Owner::new(OrganizationId::new(organization).unwrap(), owner),
                    },
                    grantee,
                )
                .unwrap(),
            PolicyAnswer::Permit { .. }
        )
    };
    let ask =
        |who: &str, owner: OwnerRef, organization: &str| granting(who, owner, organization, None);
    let person = |id: &str| OwnerRef::Person(PrincipalId::new(id).unwrap());
    let team = |id: &str| OwnerRef::Group(GroupId::new(id).unwrap());
    ![
        ask("p", person("p"), "org"),
        ask("p", team("g"), "org"),
        !ask("p", person("q"), "org"),
        !ask("p", team("h"), "org"),
        !ask("p", person("p"), "other"),
        granting("p", person("p"), "org", Some(&person("q"))),
        granting("p", person("p"), "org", Some(&team("g"))),
        granting("p", team("g"), "org", Some(&team("g"))),
        !granting("p", person("p"), "org", Some(&person("p"))),
        !granting("p", team("g"), "org", Some(&person("p"))),
    ]
    .iter()
    .all(|held| *held)
}

#[test]
fn only_someone_in_the_owner_shares_an_issue() {
    assert!(!share_grants_wrong(include_str!("policies.cedar")));
}

#[test]
fn every_generated_mutant_of_the_share_policies_is_caught() {
    let mutants: Vec<_> = nessa_policy_table::mutants(include_str!("policies.cedar"))
        .into_iter()
        .filter(|mutant| SHARE_POLICIES.contains(&mutant.policy.as_str()))
        .collect();
    assert_eq!(mutants.len(), 20);
    let reads = |role: ShareRole| match role {
        ShareRole::Read | ShareRole::Comment | ShareRole::Use => {
            role.capabilities().contains(&"read")
        }
    };
    assert!([ShareRole::Read, ShareRole::Comment, ShareRole::Use]
        .into_iter()
        .all(reads));
    let read_operand = Change::OperandDropped(
        0,
        r#"context.share.capabilities.contains("read")"#.to_owned(),
    );
    let mut skipped = 0;
    for mutant in mutants {
        if mutant.policy == "issue.share.read" && mutant.change == read_operand {
            assert!(
                first_wrong(&mutant.source).is_none(),
                "{mutant} is caught now; stop skipping it"
            );
            skipped += 1;
            continue;
        }
        let caught = if mutant.policy == "issue.person.share" {
            share_grants_wrong(&mutant.source)
        } else {
            first_wrong(&mutant.source).is_some()
        };
        assert!(caught, "{mutant} passed every share case");
    }
    assert_eq!(skipped, 1);
}

#[test]
fn a_surface_standing_for_a_person_reaches_issues_shared_with_them() {
    struct PanelForOwner;
    impl GroupClosureReader for PanelForOwner {
        fn closure(
            &self,
            _: &OrganizationId,
            principal: &PrincipalId,
        ) -> Result<GroupClosure, AccessError> {
            match principal.as_str() {
                "surface:nessa-panel" => Ok(GroupClosure {
                    revision: 1,
                    groups: Vec::new(),
                    stands_for: Some(PrincipalId::new("pe_owner").unwrap()),
                }),
                "pe_owner" | "pe_stranger" => Ok(GroupClosure {
                    revision: 1,
                    groups: Vec::new(),
                    stands_for: None,
                }),
                _ => Err(AccessError::Denied),
            }
        }
    }

    let rows = Rows(vec![(
        SharedKind::Issue,
        ISSUE,
        ShareRow {
            subject: OwnerRef::Person(PrincipalId::new("pe_owner").unwrap()),
            role: ShareRole::Comment,
            ends_at_ms: None,
        },
    )]);
    let evaluator = CedarIssuePolicyEvaluator::new()
        .unwrap()
        .with_groups(Arc::new(PanelForOwner))
        .with_shares(Arc::new(rows))
        .with_clock(Arc::new(Fixed));

    for action in [SharedAction::Read, SharedAction::Comment] {
        let panel_answer = evaluator
            .use_shared(SharedFacts {
                organization: OrganizationId::new("org").unwrap(),
                principal: PrincipalId::new("surface:nessa-panel").unwrap(),
                owner: Owner::person(
                    OrganizationId::new("org").unwrap(),
                    PrincipalId::new("pe_colleague").unwrap(),
                ),
                project: ProjectId::new(PROJECT).unwrap(),
                issue: Some(IssueId::new(ISSUE).unwrap()),
                action,
            })
            .unwrap();
        assert!(matches!(panel_answer, PolicyAnswer::Permit { .. }));

        let stranger_answer = evaluator
            .use_shared(SharedFacts {
                organization: OrganizationId::new("org").unwrap(),
                principal: PrincipalId::new("pe_stranger").unwrap(),
                owner: Owner::person(
                    OrganizationId::new("org").unwrap(),
                    PrincipalId::new("pe_colleague").unwrap(),
                ),
                project: ProjectId::new(PROJECT).unwrap(),
                issue: Some(IssueId::new(ISSUE).unwrap()),
                action,
            })
            .unwrap();
        assert!(matches!(stranger_answer, PolicyAnswer::Deny { .. }));
    }
}
