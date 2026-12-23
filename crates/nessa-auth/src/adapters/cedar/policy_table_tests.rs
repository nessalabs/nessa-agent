use super::*;
use crate::application::{
    dto::CredentialTransitionDto, origin::CredentialOrigin, ports::IssuePath,
};
use crate::domain::{
    AppCall, AppCallUsage, AudienceId, Credential, CredentialId, Grant, Initiator, IssuanceCause,
    Membership, MembershipId, MembershipRole, MembershipStatus, OrganizationId, PrincipalId,
    PrincipalKind, ResourceId,
};
use nessa_policy_table::{Change, Decision as Table, Row};

const ORG: &str = "organization-1";
const GATEWAY: &str = "gateway-1";
const MEMBERSHIP: &str = "membership-1";

#[derive(Clone, Debug)]
struct Actor {
    role: MembershipRole,
    active: bool,
    grants: Vec<(&'static str, &'static str)>,
    issuance: IssuanceCause,
    principal_kind: PrincipalKind,
    standing: crate::application::ports::PersonStanding,
}

#[derive(Clone, Debug)]
struct Target {
    organization: &'static str,
    owner: Option<&'static str>,
    panel: Option<&'static str>,
    account: Option<&'static str>,
    call: Option<AppCall>,
}

#[derive(Clone, Debug)]
enum Ask {
    Actor(Actor, &'static str, Target),
    Hold(PrincipalKind, &'static str, IssuePath),
    Issue(PrincipalKind, MembershipRole, IssuePath),
}

use IssuePath::{
    AppIssue, Bootstrap, ExternalSignIn, OwnerRecovery, ProductIssue, StoredOnLoad,
    SurfaceProvision, WebhookIssue, Window,
};
use MembershipRole::{Admin, Member};
use PrincipalKind::{Agent, Gateway, Human, Integration};

fn actor(role: MembershipRole, grants: &[&'static str]) -> Actor {
    Actor {
        role,
        active: true,
        grants: grants.iter().map(|action| (*action, GATEWAY)).collect(),
        issuance: IssuanceCause::AdminIssue,
        principal_kind: Human,
        standing: crate::application::ports::PersonStanding::Active,
    }
}

fn gateway() -> Target {
    Target {
        organization: ORG,
        owner: None,
        panel: None,
        account: None,
        call: None,
    }
}

fn app_actor() -> Actor {
    Actor {
        issuance: IssuanceCause::AppIssue,
        ..actor(Member, &["app.identity"])
    }
}

fn app_call(method: &str, capabilities: &[&str], asks: &[&str]) -> Target {
    Target {
        call: Some(AppCall {
            method: method.to_owned(),
            capabilities: capabilities.iter().map(|each| (*each).to_owned()).collect(),
            asks: asks.iter().map(|each| (*each).to_owned()).collect(),
            usage: None,
        }),
        ..gateway()
    }
}

fn app_use(method: &str, conversations: u64, running: u64, starts_run: bool) -> Target {
    Target {
        call: Some(AppCall {
            method: method.to_owned(),
            capabilities: vec![],
            asks: vec![],
            usage: Some(AppCallUsage {
                conversations,
                running,
                starts_run,
            }),
        }),
        ..gateway()
    }
}

fn organization(id: &str) -> OrganizationId {
    OrganizationId::new(id).unwrap()
}

fn resource(target: &Target) -> Resource {
    let mut resource = Resource::new(
        organization(target.organization),
        ResourceId::new(GATEWAY).unwrap(),
    );
    if let Some(owner) = target.owner {
        resource = resource.with_owner_membership(MembershipId::new(owner).unwrap());
    }
    if let Some(panel) = target.panel {
        resource = resource.with_panel_membership(MembershipId::new(panel).unwrap());
    }
    if let Some(person) = target.account {
        resource = resource.with_account_person(PrincipalId::new(person).unwrap());
    }
    if let Some(call) = &target.call {
        resource = resource.with_app_call(call.clone());
    }
    resource
}

fn evaluate(
    evaluator: &CedarPolicyEvaluator,
    actor: &Actor,
    action: &str,
    target: &Target,
) -> Result<Decision, AccessError> {
    let principal = PrincipalId::new("principal-1").unwrap();
    let membership_id = MembershipId::new(MEMBERSHIP).unwrap();
    let credential_id = CredentialId::new("credential-1").unwrap();
    let audience = AudienceId::new(GATEWAY).unwrap();
    let grants = actor
        .grants
        .iter()
        .map(|(action, id)| {
            Grant::new(
                Action::new(*action).unwrap(),
                Resource::new(organization(ORG), ResourceId::new(*id).unwrap()),
            )
        })
        .collect();
    let credential = Credential::new(
        credential_id.clone(),
        principal.clone(),
        organization(ORG),
        audience.clone(),
        100,
        200,
        grants,
    )
    .unwrap();
    let issued = credential
        .issued(
            actor.issuance,
            Initiator::Principal(PrincipalId::new("owner").unwrap()),
        )
        .unwrap();
    let origin = CredentialOrigin::restore(
        CredentialTransitionDto::record(&issued, 1, 1, Some("request".into())),
        &credential,
    )
    .unwrap();
    let status = if actor.active {
        MembershipStatus::Active
    } else {
        MembershipStatus::Disabled
    };
    let snapshot = AccessSnapshot {
        revocation: None,
        membership: Membership::new(
            membership_id.clone(),
            principal.clone(),
            organization(ORG),
            actor.role,
            status,
        ),
        credential,
        principal_kind: actor.principal_kind,
        standing: actor.standing,
        view_revision: None,
        revision: 1,
        origin,
    };
    let context = AuthContext::new(
        principal,
        organization(ORG),
        membership_id,
        credential_id,
        audience,
    );
    evaluator.evaluate(
        &context,
        &Action::new(action).unwrap(),
        &resource(target),
        &snapshot,
    )
}

fn decide(evaluator: &CedarPolicyEvaluator, row: &Row<Ask>) -> Table {
    let decided = match &row.request {
        Ask::Actor(actor, action, target) => evaluate(evaluator, actor, action, target),
        Ask::Hold(kind, action, path) => evaluator.may_hold(
            *kind,
            &Grant::new(Action::new(*action).unwrap(), resource(&gateway())),
            *path,
        ),
        Ask::Issue(kind, role, path) => {
            evaluator.may_issue(*kind, *role, &resource(&gateway()), *path)
        }
    };
    match decided {
        Ok(Decision::Allow) => Table::Allow,
        Ok(Decision::Deny) => Table::Deny,
        Err(error) => panic!("{} was not evaluated: {error:?}", row.name),
    }
}

fn allow(name: &str, ask: Ask) -> Row<Ask> {
    Row::new(name, ask, Table::Allow)
}

fn deny(name: &str, ask: Ask) -> Row<Ask> {
    Row::new(name, ask, Table::Deny)
}

const GRANTED: [(&str, &[MembershipRole], &str); 19] = [
    ("server.read", &[Member, Admin], "server.read"),
    ("conversation.read", &[Member, Admin], "conversation.read"),
    ("conversation.write", &[Member, Admin], "conversation.write"),
    ("visitor.statement", &[Member, Admin], "server.read"),
    ("environment.serve", &[Member], "environment.serve"),
    ("credential.manage", &[Admin], "credential.manage"),
    ("group.manage", &[Admin], "credential.manage"),
    ("person.manage", &[Admin], "credential.manage"),
    ("org.policy.set", &[Admin], "credential.manage"),
    ("usage.read", &[Admin], "credential.manage"),
    ("budget.manage", &[Admin], "credential.manage"),
    ("runtime.manage", &[Admin], "credential.manage"),
    ("page.read", &[Admin], "credential.manage"),
    ("page.publish", &[Admin], "credential.manage"),
    ("page.share", &[Admin], "credential.manage"),
    ("copies.read", &[Admin], "credential.manage"),
    ("copies.manage", &[Admin], "credential.manage"),
    ("accountKey.read", &[Admin], "credential.manage"),
    ("accountKey.manage", &[Admin], "credential.manage"),
];

const GRANTS: [&str; 6] = [
    "server.read",
    "conversation.read",
    "conversation.write",
    "environment.serve",
    "credential.manage",
    "app.identity",
];

fn granted_rows(rows: &mut Vec<Row<Ask>>) {
    for (action, roles, grant) in GRANTED {
        for role in [Member, Admin] {
            let ask = Ask::Actor(actor(role, &[grant]), action, gateway());
            rows.push(if roles.contains(&role) {
                allow("granted-role-allowed", ask)
            } else {
                deny("other-role-refused", ask)
            });
        }
        let role = roles[0];
        let inactive = Actor {
            active: false,
            ..actor(role, &[grant])
        };
        rows.push(deny(
            "inactive-refused",
            Ask::Actor(inactive, action, gateway()),
        ));
        let others: Vec<&'static str> =
            GRANTS.into_iter().filter(|other| *other != grant).collect();
        rows.push(deny(
            "ungranted-refused",
            Ask::Actor(actor(role, &others), action, gateway()),
        ));
        let elsewhere = Actor {
            grants: vec![(grant, "gateway-2")],
            ..actor(role, &[])
        };
        rows.push(deny(
            "ungranted-refused",
            Ask::Actor(elsewhere, action, gateway()),
        ));
        let foreign = Target {
            organization: "organization-2",
            ..gateway()
        };
        rows.push(deny(
            "other-organization-refused",
            Ask::Actor(actor(role, &[grant]), action, foreign),
        ));
    }
}

fn account_rows(rows: &mut Vec<Row<Ask>>) {
    let whose = |action, account| {
        let target = Target {
            account: Some(account),
            ..gateway()
        };
        Ask::Actor(actor(Admin, &["credential.manage"]), action, target)
    };
    for action in ["copies.read", "copies.manage", "accountKey.manage"] {
        rows.push(allow("account-its-person", whose(action, "principal-1")));
        rows.push(deny("account-another-admin", whose(action, "principal-2")));
    }
    for action in ["accountKey.read", "page.publish"] {
        rows.push(allow("account-every-admin", whose(action, "principal-2")));
    }
}

fn app_issue_rows(rows: &mut Vec<Row<Ask>>) {
    let admin = || actor(Admin, &["credential.manage"]);
    let with = |owner: Option<&'static str>, panel: Option<&'static str>| Target {
        owner,
        panel,
        ..gateway()
    };
    let issue = |actor: Actor, target: Target| Ask::Actor(actor, "appCredential.issue", target);
    rows.push(allow(
        "app-owner-issues",
        issue(admin(), with(Some(MEMBERSHIP), None)),
    ));
    rows.push(allow(
        "app-owner-issues",
        issue(admin(), with(Some("membership-2"), Some(MEMBERSHIP))),
    ));
    for (owner, panel) in [
        (Some("membership-2"), None),
        (Some("membership-2"), Some("membership-3")),
        (None, None),
    ] {
        rows.push(deny(
            "other-admin-refused-app",
            issue(admin(), with(owner, panel)),
        ));
    }
    rows.push(deny(
        "ownerless-app-refused",
        issue(admin(), with(None, Some(MEMBERSHIP))),
    ));
    rows.push(deny(
        "member-cannot-issue-app",
        issue(
            actor(Member, &["credential.manage"]),
            with(Some(MEMBERSHIP), None),
        ),
    ));
    rows.push(deny(
        "ungranted-admin-cannot-issue-app",
        issue(actor(Admin, &["server.read"]), with(Some(MEMBERSHIP), None)),
    ));
}

const PERSON_KINDS: [PrincipalKind; 3] = [Human, Agent, Integration];
const PERSON_HOLDS: [&str; 4] = [
    "server.read",
    "credential.manage",
    "conversation.read",
    "conversation.write",
];
const ADMIN_PATHS: [IssuePath; 5] = [
    Bootstrap,
    SurfaceProvision,
    OwnerRecovery,
    Window,
    ExternalSignIn,
];

fn hold_rows(rows: &mut Vec<Row<Ask>>) {
    for kind in PERSON_KINDS {
        rows.push(allow(
            "person-holds",
            Ask::Hold(kind, "server.read", Bootstrap),
        ));
        rows.push(deny(
            "person-holds",
            Ask::Hold(kind, "environment.serve", Bootstrap),
        ));
    }
    for action in PERSON_HOLDS {
        rows.push(allow("person-holds", Ask::Hold(Human, action, Bootstrap)));
        if action != "conversation.read" {
            rows.push(deny("peer-holds", Ask::Hold(Gateway, action, Bootstrap)));
        }
    }
    rows.push(deny(
        "administration-not-product",
        Ask::Hold(Human, "credential.manage", ProductIssue),
    ));
    rows.push(allow(
        "administration-not-product",
        Ask::Hold(Human, "server.read", ProductIssue),
    ));
    rows.push(allow(
        "app-author-stored",
        Ask::Hold(Integration, "app.author", StoredOnLoad),
    ));
    rows.push(deny(
        "app-author-stored",
        Ask::Hold(Human, "app.author", StoredOnLoad),
    ));
    rows.push(deny(
        "app-author-stored",
        Ask::Hold(Integration, "app.author", ProductIssue),
    ));
    rows.push(deny(
        "app-identity-only",
        Ask::Hold(Integration, "app.identity", StoredOnLoad),
    ));
    rows.push(allow(
        "app-identity-only",
        Ask::Hold(Integration, "app.identity", AppIssue),
    ));
    rows.push(deny(
        "app-identity-only",
        Ask::Hold(Human, "app.identity", AppIssue),
    ));
    rows.push(deny(
        "app-identity-only",
        Ask::Hold(Integration, "server.read", AppIssue),
    ));
    rows.push(deny(
        "app-identity-only",
        Ask::Hold(Integration, "app.author", AppIssue),
    ));
    for action in ["conversation.read", "environment.serve"] {
        rows.push(allow(
            "peer-holds",
            Ask::Hold(Gateway, action, StoredOnLoad),
        ));
    }
    rows.push(deny(
        "peer-holds",
        Ask::Hold(Gateway, "server.read", StoredOnLoad),
    ));
    rows.push(deny(
        "peer-holds",
        Ask::Hold(Human, "environment.serve", StoredOnLoad),
    ));
    rows.push(allow(
        "webhook-reads-only",
        Ask::Hold(Integration, "conversation.read", WebhookIssue),
    ));
    for (kind, action) in [
        (Integration, "server.read"),
        (Human, "conversation.read"),
        (Gateway, "conversation.read"),
    ] {
        rows.push(deny(
            "webhook-reads-only",
            Ask::Hold(kind, action, WebhookIssue),
        ));
    }
    rows.push(allow(
        "webhook-reads-only",
        Ask::Hold(Integration, "server.read", ProductIssue),
    ));
}

fn issue_rows(rows: &mut Vec<Row<Ask>>) {
    for kind in PERSON_KINDS {
        rows.push(allow(
            "member-issued",
            Ask::Issue(kind, Member, ProductIssue),
        ));
        rows.push(allow(
            "admin-issued-on-its-paths",
            Ask::Issue(kind, Admin, Bootstrap),
        ));
    }
    rows.push(deny(
        "member-issued",
        Ask::Issue(Gateway, Member, ProductIssue),
    ));
    for path in ADMIN_PATHS {
        rows.push(allow(
            "admin-issued-on-its-paths",
            Ask::Issue(Human, Admin, path),
        ));
    }
    for path in [ProductIssue, AppIssue, WebhookIssue, StoredOnLoad] {
        rows.push(deny(
            "admin-issued-on-its-paths",
            Ask::Issue(Human, Admin, path),
        ));
    }
    rows.push(deny(
        "admin-issued-on-its-paths",
        Ask::Issue(Gateway, Admin, Bootstrap),
    ));
    rows.push(deny(
        "webhook-integration-only",
        Ask::Issue(Human, Member, WebhookIssue),
    ));
    rows.push(allow(
        "webhook-integration-only",
        Ask::Issue(Integration, Member, WebhookIssue),
    ));
}

const PRODUCT_ORIGINS: [IssuanceCause; 7] = [
    IssuanceCause::Bootstrap,
    IssuanceCause::AdminIssue,
    IssuanceCause::DevicePairing,
    IssuanceCause::SurfaceProvision,
    IssuanceCause::OwnerRecovery,
    IssuanceCause::WindowIssue,
    IssuanceCause::ExternalSignIn,
];

fn session_rows(rows: &mut Vec<Row<Ask>>) {
    let enter = |issuance, active| Actor {
        issuance,
        active,
        ..actor(Member, &[])
    };
    for issuance in PRODUCT_ORIGINS {
        rows.push(allow(
            "product-session-enters",
            Ask::Actor(enter(issuance, true), "session.enter", gateway()),
        ));
    }
    for issuance in [IssuanceCause::AppIssue, IssuanceCause::WebhookIssue] {
        rows.push(deny(
            "product-session-enters",
            Ask::Actor(enter(issuance, true), "session.enter", gateway()),
        ));
    }
    rows.push(deny(
        "product-session-enters",
        Ask::Actor(
            enter(IssuanceCause::AdminIssue, false),
            "session.enter",
            gateway(),
        ),
    ));
    let foreign = Target {
        organization: "organization-2",
        ..gateway()
    };
    rows.push(deny(
        "session-stays-in-organization",
        Ask::Actor(
            enter(IssuanceCause::AdminIssue, true),
            "session.enter",
            foreign,
        ),
    ));
    rows.push(allow(
        "app-session-enters",
        Ask::Actor(app_actor(), "appCredential.enter", gateway()),
    ));
    for refused in [
        Actor {
            role: Admin,
            ..app_actor()
        },
        Actor {
            issuance: IssuanceCause::AdminIssue,
            ..app_actor()
        },
        Actor {
            grants: vec![],
            ..app_actor()
        },
        Actor {
            active: false,
            ..app_actor()
        },
    ] {
        rows.push(deny(
            "app-session-enters",
            Ask::Actor(refused, "appCredential.enter", gateway()),
        ));
    }
}

const APP_CALLS: [(&str, &[&str]); 11] = [
    ("list", &["conversation.list"]),
    (
        "read",
        &[
            "conversation.read",
            "conversation.readEarlier",
            "conversation.receipt",
            "conversation.messageStatus",
        ],
    ),
    ("create", &["conversation.create"]),
    ("subscribe", &["conversation.observe"]),
    ("stop", &["conversation.stop"]),
    ("send", &["conversation.send", "conversation.steer"]),
    ("issues", &["issue.create", "issue.list", "issue.read"]),
    ("artifacts", &["artifact.save"]),
    ("tabs", &["tab.open"]),
    ("tabs", &["reference.open"]),
    (
        "records",
        &[
            "record.list",
            "record.read",
            "record.write",
            "record.delete",
        ],
    ),
];

fn app_call_rows(rows: &mut Vec<Row<Ask>>) {
    let call = |actor: Actor, target: Target| Ask::Actor(actor, "appCredential.call", target);
    for (capability, methods) in APP_CALLS {
        let others: Vec<&'static str> = APP_CALLS
            .iter()
            .map(|(other, _)| *other)
            .filter(|other| *other != capability)
            .collect();
        for method in methods.iter().copied() {
            rows.push(allow(
                "app-calls-its-capability",
                call(app_actor(), app_call(method, &[capability], &[])),
            ));
            rows.push(deny(
                "app-calls-its-capability",
                call(app_actor(), app_call(method, &others, &[])),
            ));
        }
        for refused in [
            Actor {
                active: false,
                ..app_actor()
            },
            Actor {
                issuance: IssuanceCause::AdminIssue,
                ..app_actor()
            },
            Actor {
                grants: vec![],
                ..app_actor()
            },
        ] {
            rows.push(deny(
                "app-calls-its-capability",
                call(refused, app_call(methods[0], &[capability], &[])),
            ));
        }
        rows.push(deny(
            "app-calls-its-capability",
            call(
                app_actor(),
                app_call("conversation.delete", &[capability], &[]),
            ),
        ));
    }
    for asked in ["fullAccess", "channel", "environment", "linkedFiles"] {
        rows.push(deny(
            "app-asks-refused",
            call(
                app_actor(),
                app_call("conversation.list", &["list"], &[asked]),
            ),
        ));
    }
    rows.push(deny("app-asks-refused", call(app_actor(), gateway())));
    rows.push(allow(
        "app-own-project-with-tabs",
        call(
            app_actor(),
            app_call("conversation.create", &["create", "tabs"], &["ownProject"]),
        ),
    ));
    rows.push(deny(
        "app-own-project-with-tabs",
        call(
            app_actor(),
            app_call("conversation.create", &["create"], &["ownProject"]),
        ),
    ));
    rows.push(deny(
        "app-own-project-with-tabs",
        call(
            app_actor(),
            app_call(
                "conversation.create",
                &["create", "issues"],
                &["ownProject"],
            ),
        ),
    ));
    rows.push(allow(
        "app-issues-in-own-project",
        call(
            app_actor(),
            app_call("issue.create", &["issues"], &["ownProject"]),
        ),
    ));
    rows.push(deny(
        "app-issues-in-own-project",
        call(
            app_actor(),
            app_call("issue.create", &["issues", "tabs"], &["channel"]),
        ),
    ));
    for method in ["issue.list", "issue.read"] {
        rows.push(allow(
            "app-issues-in-own-project",
            call(app_actor(), app_call(method, &["issues"], &["ownProject"])),
        ));
        rows.push(deny(
            "app-issues-in-own-project",
            call(app_actor(), app_call(method, &["tabs"], &["ownProject"])),
        ));
    }
    for method in ["issue.create", "issue.list", "issue.read"] {
        rows.push(allow(
            "app-all-issues-asked-for",
            call(
                app_actor(),
                app_call(method, &["issues", "allIssues"], &["otherProject"]),
            ),
        ));
        rows.push(deny(
            "app-all-issues-asked-for",
            call(
                app_actor(),
                app_call(method, &["issues"], &["otherProject"]),
            ),
        ));
    }
    rows.push(deny(
        "app-all-issues-asked-for",
        call(
            app_actor(),
            app_call(
                "conversation.list",
                &["list", "issues", "allIssues"],
                &["otherProject"],
            ),
        ),
    ));
    rows.push(allow(
        "app-lead-in-own-project",
        call(
            app_actor(),
            app_call(
                "issue.create",
                &["issues", "tabs"],
                &["ownProject", "startLead"],
            ),
        ),
    ));
    for (method, capabilities, asks) in [
        (
            "issue.create",
            &["issues"][..],
            &["ownProject", "startLead"][..],
        ),
        (
            "issue.create",
            &["tabs"][..],
            &["ownProject", "startLead"][..],
        ),
        ("issue.create", &["issues", "tabs"][..], &["startLead"][..]),
        (
            "issue.create",
            &["issues", "tabs", "allIssues"][..],
            &["otherProject", "startLead"][..],
        ),
        (
            "issue.list",
            &["issues", "tabs"][..],
            &["ownProject", "startLead"][..],
        ),
    ] {
        rows.push(deny(
            "app-lead-in-own-project",
            call(app_actor(), app_call(method, capabilities, asks)),
        ));
    }
}

fn app_chat_access_rows(rows: &mut Vec<Row<Ask>>) {
    let call = |actor: Actor, target: Target| Ask::Actor(actor, "appCredential.call", target);
    let reads = [
        "conversation.list",
        "conversation.read",
        "conversation.readEarlier",
        "conversation.receipt",
        "conversation.messageStatus",
        "conversation.observe",
    ];
    let changes = [
        "conversation.create",
        "conversation.stop",
        "conversation.send",
        "conversation.steer",
        "conversation.fork",
    ];
    for method in reads.into_iter().chain(changes) {
        rows.push(allow(
            "app-all-chats",
            call(app_actor(), app_call(method, &["allChats"], &[])),
        ));
    }
    for method in reads {
        rows.push(allow(
            "app-read-others",
            call(app_actor(), app_call(method, &["readOthers"], &[])),
        ));
    }
    for method in changes {
        rows.push(deny(
            "app-read-others",
            call(app_actor(), app_call(method, &["readOthers"], &[])),
        ));
    }
    for method in [
        "conversation.answer",
        "conversation.setApprovalMode",
        "conversation.delete",
        "issue.list",
    ] {
        rows.push(deny(
            "app-all-chats",
            call(app_actor(), app_call(method, &["allChats"], &[])),
        ));
    }
    for refused in [
        Actor {
            active: false,
            ..app_actor()
        },
        Actor {
            issuance: IssuanceCause::AdminIssue,
            ..app_actor()
        },
        Actor {
            grants: vec![],
            ..app_actor()
        },
    ] {
        rows.push(deny(
            "app-all-chats",
            call(refused, app_call("conversation.fork", &["allChats"], &[])),
        ));
    }
    rows.push(deny(
        "app-all-chats",
        call(
            app_actor(),
            app_call(
                "conversation.fork",
                &[
                    "list",
                    "read",
                    "create",
                    "send",
                    "stop",
                    "subscribe",
                    "readOthers",
                ],
                &[],
            ),
        ),
    ));
    for asked in ["channel", "fullAccess", "ownProject"] {
        rows.push(allow(
            "app-all-chats-starts",
            call(
                app_actor(),
                app_call("conversation.create", &["allChats"], &[asked]),
            ),
        ));
        rows.push(deny(
            "app-all-chats-starts",
            call(
                app_actor(),
                app_call("conversation.create", &["create", "readOthers"], &[asked]),
            ),
        ));
        rows.push(deny(
            "app-all-chats-starts",
            call(
                app_actor(),
                app_call("conversation.send", &["allChats"], &[asked]),
            ),
        ));
    }
    for asked in ["environment", "linkedFiles"] {
        rows.push(deny(
            "app-all-chats-starts",
            call(
                app_actor(),
                app_call("conversation.create", &["allChats"], &[asked]),
            ),
        ));
    }
}

fn app_save_rows(rows: &mut Vec<Row<Ask>>) {
    let call = |actor: Actor, target: Target| Ask::Actor(actor, "appCredential.call", target);
    rows.push(allow(
        "app-saves-in-own-project",
        call(
            app_actor(),
            app_call("artifact.save", &["artifacts"], &["ownProject"]),
        ),
    ));
    for (capabilities, asks) in [
        (&["artifacts"][..], &["otherProject"][..]),
        (
            &["artifacts", "issues", "allIssues"][..],
            &["otherProject"][..],
        ),
        (&["artifacts"][..], &["channel"][..]),
        (&["artifacts"][..], &["ownProject", "startLead"][..]),
        (&["tabs", "issues"][..], &["ownProject"][..]),
    ] {
        rows.push(deny(
            "app-saves-in-own-project",
            call(app_actor(), app_call("artifact.save", capabilities, asks)),
        ));
    }
    rows.push(deny(
        "app-saves-in-own-project",
        call(
            app_actor(),
            app_call("conversation.create", &["artifacts"], &["ownProject"]),
        ),
    ));
}

fn app_tab_rows(rows: &mut Vec<Row<Ask>>) {
    let call = |method: &str, capabilities: &[&str], asks: &[&str]| {
        Ask::Actor(
            app_actor(),
            "appCredential.call",
            app_call(method, capabilities, asks),
        )
    };
    for ask in ["webPage", "ownProject"] {
        rows.push(allow(
            "app-opens-its-tabs",
            call("tab.open", &["tabs"], &[ask]),
        ));
        rows.push(deny(
            "app-opens-its-tabs",
            call(
                "tab.open",
                &["create", "read", "artifacts", "issues"],
                &[ask],
            ),
        ));
    }
    for ask in ["otherProject", "channel", "startLead"] {
        rows.push(deny(
            "app-opens-its-tabs",
            call(
                "tab.open",
                &["tabs", "issues", "allIssues", "readOthers"],
                &[ask],
            ),
        ));
    }
    for (method, capability) in [
        ("conversation.create", "create"),
        ("issue.create", "issues"),
        ("artifact.save", "artifacts"),
    ] {
        rows.push(deny(
            "app-opens-its-tabs",
            call(method, &[capability, "tabs"], &["webPage"]),
        ));
    }
}

fn app_use_rows(rows: &mut Vec<Row<Ask>>) {
    let using = |target: Target| Ask::Actor(app_actor(), "appCredential.use", target);
    rows.push(allow(
        "app-within-limits",
        using(app_use("conversation.create", 9_999, 0, false)),
    ));
    rows.push(deny(
        "app-within-limits",
        using(app_use("conversation.create", 10_000, 0, false)),
    ));
    rows.push(allow(
        "app-within-limits",
        using(app_use("conversation.read", 10_000, 0, false)),
    ));
    rows.push(allow(
        "app-within-limits",
        using(app_use("conversation.send", 0, 31, true)),
    ));
    rows.push(deny(
        "app-within-limits",
        using(app_use("conversation.send", 0, 32, true)),
    ));
    rows.push(allow(
        "app-within-limits",
        using(app_use("conversation.send", 0, 32, false)),
    ));
    rows.push(deny(
        "app-within-limits",
        using(app_call("conversation.read", &["read"], &[])),
    ));
    for refused in [
        Actor {
            active: false,
            ..app_actor()
        },
        Actor {
            issuance: IssuanceCause::AdminIssue,
            ..app_actor()
        },
        Actor {
            grants: vec![],
            ..app_actor()
        },
    ] {
        rows.push(deny(
            "app-within-limits",
            Ask::Actor(
                refused,
                "appCredential.use",
                app_use("conversation.read", 0, 0, false),
            ),
        ));
    }
}

fn standing_rows(rows: &mut Vec<Row<Ask>>) {
    use crate::application::ports::PersonStanding::{NotAPerson, Removed, Suspended, Unlisted};
    for standing in [Suspended, Removed, Unlisted, NotAPerson] {
        let mut who = actor(Member, &["server.read"]);
        who.standing = standing;
        rows.push(deny(
            &format!("human with standing {} denied", standing.as_str()),
            Ask::Actor(who, "server.read", gateway()),
        ));
    }
    for kind in [Integration, Gateway] {
        let mut who = actor(Member, &["server.read"]);
        who.principal_kind = kind;
        who.standing = NotAPerson;
        rows.push(allow(
            &format!("{kind:?} with not_a_person allowed"),
            Ask::Actor(who, "server.read", gateway()),
        ));
    }
}

fn owner_surface_rows(rows: &mut Vec<Row<Ask>>) {
    let surface = |issuance, active| Actor {
        issuance,
        active,
        ..actor(Member, &[])
    };
    for issuance in PRODUCT_ORIGINS {
        let ask = Ask::Actor(surface(issuance, true), "owner.surface", gateway());
        if issuance == IssuanceCause::DevicePairing {
            rows.push(deny("paired-device-refused-owner-surface", ask));
        } else {
            rows.push(allow("owner-surface-allowed", ask));
        }
    }
    rows.push(deny(
        "owner-surface-inactive-refused",
        Ask::Actor(
            surface(IssuanceCause::AdminIssue, false),
            "owner.surface",
            gateway(),
        ),
    ));
    let paired_visitor = Actor {
        issuance: IssuanceCause::DevicePairing,
        ..actor(Member, &["server.read"])
    };
    rows.push(deny(
        "paired-device-refused-visitor-statement",
        Ask::Actor(paired_visitor, "visitor.statement", gateway()),
    ));
}

fn table() -> Vec<Row<Ask>> {
    let mut rows = Vec::new();
    granted_rows(&mut rows);
    account_rows(&mut rows);
    app_issue_rows(&mut rows);
    hold_rows(&mut rows);
    issue_rows(&mut rows);
    session_rows(&mut rows);
    app_call_rows(&mut rows);
    app_chat_access_rows(&mut rows);
    app_save_rows(&mut rows);
    app_tab_rows(&mut rows);
    app_use_rows(&mut rows);
    standing_rows(&mut rows);
    owner_surface_rows(&mut rows);
    rows
}

fn holds(scenario: &str) {
    let evaluator = CedarPolicyEvaluator::new().unwrap();
    nessa_policy_table::assert_scenario(&evaluator, &table(), scenario, decide);
}

#[test]
fn spec_authz_001_granted_role_allowed() {
    holds("granted-role-allowed");
}

#[test]
fn spec_authz_001_other_role_refused() {
    holds("other-role-refused");
}

#[test]
fn spec_authz_001_inactive_refused() {
    holds("inactive-refused");
}

#[test]
fn spec_authz_001_ungranted_refused() {
    holds("ungranted-refused");
}

#[test]
fn spec_authz_001_other_organization_refused() {
    holds("other-organization-refused");
}

#[test]
fn spec_copy_025_only_the_person_signed_in_uses_their_copies_and_key() {
    holds("account-its-person");
    holds("account-another-admin");
    holds("account-every-admin");
}

#[test]
fn spec_authz_002_app_owner_issues() {
    holds("app-owner-issues");
}

#[test]
fn spec_authz_002_other_admin_refused_app() {
    holds("other-admin-refused-app");
}

#[test]
fn spec_authz_002_member_cannot_issue_app() {
    holds("member-cannot-issue-app");
}

#[test]
fn spec_authz_002_ungranted_admin_cannot_issue_app() {
    holds("ungranted-admin-cannot-issue-app");
}

#[test]
fn spec_authz_002_ownerless_app_refused() {
    holds("ownerless-app-refused");
}

#[test]
fn spec_authz_003_person_holds() {
    holds("person-holds");
}

#[test]
fn spec_authz_003_administration_not_product() {
    holds("administration-not-product");
}

#[test]
fn spec_authz_003_app_author_stored() {
    holds("app-author-stored");
}

#[test]
fn spec_authz_003_app_identity_only() {
    holds("app-identity-only");
}

#[test]
fn spec_authz_003_peer_holds() {
    holds("peer-holds");
}

#[test]
fn spec_authz_003_webhook_reads_only() {
    holds("webhook-reads-only");
}

#[test]
fn spec_authz_004_member_issued() {
    holds("member-issued");
}

#[test]
fn spec_authz_004_admin_issued_on_its_paths() {
    holds("admin-issued-on-its-paths");
}

#[test]
fn spec_authz_004_webhook_integration_only() {
    holds("webhook-integration-only");
}

#[test]
fn spec_authz_005_product_session_enters() {
    holds("product-session-enters");
}

#[test]
fn spec_authz_005_session_stays_in_organization() {
    holds("session-stays-in-organization");
}

#[test]
fn spec_authz_005_app_session_enters() {
    holds("app-session-enters");
}

#[test]
fn spec_authz_006_app_calls_its_capability() {
    holds("app-calls-its-capability");
}

#[test]
fn spec_authz_006_app_asks_refused() {
    holds("app-asks-refused");
}

#[test]
fn spec_authz_006_app_within_limits() {
    holds("app-within-limits");
}

#[test]
fn spec_plugin_003_an_app_saves_an_artifact_only_in_its_own_project_with_artifacts() {
    holds("app-saves-in-own-project");
}

#[test]
fn spec_apptab_001_an_app_opens_only_pages_and_its_own_projects_tabs_with_tabs() {
    holds("app-opens-its-tabs");
}

#[test]
fn spec_plugin_003_an_app_starts_a_lead_only_in_its_own_project_with_issues_and_tabs() {
    holds("app-lead-in-own-project");
}

#[test]
fn spec_appchats_003_only_an_app_with_all_chats_changes_or_forks_a_persons_chats() {
    holds("app-all-chats");
}

#[test]
fn spec_appchats_003_an_app_with_all_chats_starts_in_any_project_and_at_full_access() {
    holds("app-all-chats-starts");
}

#[test]
fn spec_appchats_003_an_app_that_reads_others_changes_nothing() {
    holds("app-read-others");
}

const ROLE_CLOSED: &str =
    "MembershipRole has only member and admin, so no request reaches a third role";
const APP_PATH_FENCED: &str =
    "hold.app_only forbids all on the app path but an integration's app.identity";
const MEMBER_ISSUED_ANYWHERE: &str =
    "MembershipRole has only member and admin, and issue.member issues a member on every admin path";

#[test]
fn every_access_policy_mutant_breaks_a_row() {
    let dropped = |condition: &str| Change::OperandDropped(0, condition.to_owned());
    let unguarded =
        |policy, attribute: &str| (policy, dropped(&format!("resource has {attribute}")));
    let mut invalid = vec![
        unguarded("app_credential.owner_only", "ownerMembershipId"),
        unguarded("nessa_account.its_person_only", "accountPerson"),
        unguarded("app_call.shape", "appAsks"),
        unguarded("app_use.limits", "appMethod"),
        unguarded("app_use.limits", "appConversations"),
        unguarded("app_use.limits", "appRunning"),
        unguarded("app_use.limits", "appStartsRun"),
    ];
    for policy in [
        "app_call.list",
        "app_call.read",
        "app_call.create",
        "app_call.subscribe",
        "app_call.stop",
        "app_call.send",
        "app_call.fork",
        "app_call.issues",
        "app_call.artifacts",
        "app_call.tabs",
        "app_call.records",
        "app_call.references",
    ] {
        invalid.push(unguarded(policy, "appCapabilities"));
        invalid.push(unguarded(policy, "appMethod"));
    }
    let either_role = r#"(principal.role == "member" || principal.role == "admin")"#;
    let equivalent = [
        ("server.read", dropped(either_role), ROLE_CLOSED),
        ("conversation.read", dropped(either_role), ROLE_CLOSED),
        ("conversation.write", dropped(either_role), ROLE_CLOSED),
        ("visitor.statement", dropped(either_role), ROLE_CLOSED),
        (
            "issue.admin",
            dropped(r#"principal.role == "admin""#),
            MEMBER_ISSUED_ANYWHERE,
        ),
        (
            "hold.app_identity",
            dropped(r#"principal.kind == "integration""#),
            APP_PATH_FENCED,
        ),
        (
            "hold.app_identity",
            dropped(r#"context.action == "app.identity""#),
            APP_PATH_FENCED,
        ),
    ];
    nessa_policy_table::check(
        POLICIES,
        |policies| CedarPolicyEvaluator::from_sources(SCHEMA, policies),
        &table(),
        decide,
    )
    .assert_caught_but_equivalent(&invalid, &equivalent);
}
