use super::*;
use nessa_auth::application::{
    dto::CredentialTransitionDto, origin::CredentialOrigin, ports::IssuePath,
};
use nessa_auth::domain::{
    AudienceId, Credential, CredentialId, Grant, Initiator, IssuanceCause, Membership,
    MembershipId, MembershipRole, MembershipStatus, OrganizationId, PrincipalId, PrincipalKind,
    ResourceId,
};
use nessa_auth::for_stores::{AppCall, AppCallUsage};
use nessa_policy_table::{Change, Decision as Table, Row};
use nessa_types::app_rights::{
    AppMethodRight, AppRightAccess as Access, AppRightGroup as Group, AppRightReach as Reach,
    PluginRight,
};
use nessa_types::permissions::{owner, MANAGE, PAIRED_READER, READ, WORK};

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
    standing: nessa_auth::application::ports::PersonStanding,
}

#[derive(Clone, Debug)]
struct Target {
    organization: &'static str,
    owner: Option<&'static str>,
    panel: Option<&'static str>,
    account: Option<&'static str>,
    call: Option<Box<AppCall>>,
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
        standing: nessa_auth::application::ports::PersonStanding::Active,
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

const CREATES_CHAT: (Group, Access) = (Group::Sessions, Access::Change);
const CREATES_ISSUE: (Group, Access) = (Group::Issues, Access::Change);
const STARTS_CALL: (Group, Access) = (Group::Voice, Access::Change);

fn app_call(
    (group, access): (Group, Access),
    reach: Reach,
    rights: &[PluginRight],
    asks: &[&str],
) -> Target {
    Target {
        call: Some(Box::new(AppCall {
            method: "any.method".to_owned(),
            rights: rights.to_vec(),
            need: Some((
                AppMethodRight {
                    group,
                    access,
                    reach,
                },
                reach,
            )),
            asks: asks.iter().map(|each| (*each).to_owned()).collect(),
            usage: None,
        })),
        ..gateway()
    }
}

fn app_use(method: &str, conversations: u64, running: u64, starts_run: bool) -> Target {
    Target {
        call: Some(Box::new(AppCall {
            method: method.to_owned(),
            rights: vec![],
            need: None,
            asks: vec![],
            usage: Some(AppCallUsage {
                conversations,
                running,
                starts_run,
            }),
        })),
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
        resource = nessa_auth::for_stores::with_owner_membership(
            resource,
            MembershipId::new(owner).unwrap(),
        );
    }
    if let Some(panel) = target.panel {
        resource = nessa_auth::for_stores::with_panel_membership(
            resource,
            MembershipId::new(panel).unwrap(),
        );
    }
    if let Some(person) = target.account {
        resource = resource.with_account_person(PrincipalId::new(person).unwrap());
    }
    if let Some(call) = &target.call {
        resource = nessa_auth::for_stores::with_app_call(resource, (**call).clone());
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
    let context = nessa_auth::for_stores::auth_context(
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

const APART: [&str; 2] = ["environment.serve", "app.identity"];

fn granted_rows(rows: &mut Vec<Row<Ask>>) {
    let either: &[MembershipRole] = &[Member, Admin];
    let held = WORK
        .into_iter()
        .chain(READ)
        .map(|permission| (permission, either));
    let administration = MANAGE.map(|permission| (permission, &[Admin][..]));
    let serving = [("environment.serve", &[Member][..])];
    for (grant, roles) in serving.into_iter().chain(administration).chain(held) {
        let action = grant;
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
        let others: Vec<&'static str> = owner()
            .into_iter()
            .chain(APART)
            .filter(|other| *other != grant)
            .collect();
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
        Ask::Actor(actor(Admin, &[action]), action, target)
    };
    for action in ["copies.read", "copies.change", "cloudDevices.change"] {
        rows.push(allow("account-its-person", whose(action, "principal-1")));
        rows.push(deny("account-another-admin", whose(action, "principal-2")));
    }
    for action in ["cloudDevices.read", "pages.publish"] {
        rows.push(allow("account-every-admin", whose(action, "principal-2")));
    }
}

fn messages_rows(rows: &mut Vec<Row<Ask>>) {
    let another = Some("membership-2");
    let of = |owner, panel| Target {
        owner,
        panel,
        ..gateway()
    };
    let asks = |target| {
        Ask::Actor(
            actor(Admin, &["messages.manage"]),
            "messages.manage",
            target,
        )
    };
    for target in [of(Some(MEMBERSHIP), None), of(another, Some(MEMBERSHIP))] {
        rows.push(allow("messages-their-person", asks(target)));
    }
    for target in [of(another, None), of(another, Some("membership-3"))] {
        rows.push(deny("messages-another-admin", asks(target)));
    }
    let paired = Actor {
        issuance: IssuanceCause::DevicePairing,
        ..actor(Admin, &["messages.manage"])
    };
    rows.push(deny(
        "messages-paired-device",
        Ask::Actor(paired, "messages.manage", of(Some(MEMBERSHIP), None)),
    ));
    let everything = [PluginRight::Everything];
    let app = Target {
        owner: another,
        ..app_call(
            (Group::Messages, Access::Read),
            Reach::Everywhere,
            &everything,
            &[],
        )
    };
    let admin = Actor {
        role: Admin,
        ..app_actor()
    };
    rows.push(allow(
        "messages-plugin-of-their-person",
        Ask::Actor(admin, "messages.manage", app),
    ));
}

fn app_issue_rows(rows: &mut Vec<Row<Ask>>) {
    let admin = || actor(Admin, &["plugins.manage"]);
    let with = |owner: Option<&'static str>, panel: Option<&'static str>| Target {
        owner,
        panel,
        ..gateway()
    };
    let issue = |actor: Actor, target: Target| Ask::Actor(actor, "appCredential.issue", target);
    let others: Vec<&'static str> = owner()
        .into_iter()
        .filter(|other| *other != "plugins.manage")
        .collect();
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
            actor(Member, &["plugins.manage"]),
            with(Some(MEMBERSHIP), None),
        ),
    ));
    rows.push(deny(
        "ungranted-admin-cannot-issue-app",
        issue(actor(Admin, &others), with(Some(MEMBERSHIP), None)),
    ));
    rows.push(deny(
        "ungranted-admin-cannot-issue-app",
        issue(
            Actor {
                grants: vec![("plugins.manage", "gateway-2")],
                ..actor(Admin, &[])
            },
            with(Some(MEMBERSHIP), None),
        ),
    ));
    rows.push(deny(
        "inactive-refused",
        issue(
            Actor {
                active: false,
                ..admin()
            },
            with(Some(MEMBERSHIP), None),
        ),
    ));
}

const PERSON_KINDS: [PrincipalKind; 3] = [Human, Agent, Integration];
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
            Ask::Hold(kind, "machines.read", Bootstrap),
        ));
        rows.push(deny(
            "person-holds",
            Ask::Hold(kind, "environment.serve", Bootstrap),
        ));
    }
    for action in owner() {
        rows.push(allow("person-holds", Ask::Hold(Human, action, Bootstrap)));
        if !PAIRED_READER.contains(&action) {
            rows.push(deny("peer-holds", Ask::Hold(Gateway, action, Bootstrap)));
        }
    }
    for action in MANAGE {
        rows.push(deny(
            "administration-not-product",
            Ask::Hold(Human, action, ProductIssue),
        ));
    }
    rows.push(allow(
        "administration-not-product",
        Ask::Hold(Human, "machines.read", ProductIssue),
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
        Ask::Hold(Integration, "machines.read", AppIssue),
    ));
    rows.push(deny(
        "app-identity-only",
        Ask::Hold(Integration, "app.author", AppIssue),
    ));
    for action in PAIRED_READER.into_iter().chain(["environment.serve"]) {
        rows.push(allow(
            "peer-holds",
            Ask::Hold(Gateway, action, StoredOnLoad),
        ));
    }
    rows.push(deny(
        "peer-holds",
        Ask::Hold(Gateway, "machines.read", StoredOnLoad),
    ));
    rows.push(deny(
        "peer-holds",
        Ask::Hold(Human, "environment.serve", StoredOnLoad),
    ));
    rows.push(allow(
        "webhook-reads-only",
        Ask::Hold(Integration, "sessions.history", WebhookIssue),
    ));
    for (kind, action) in [
        (Integration, "machines.read"),
        (Integration, "artifacts.read"),
        (Human, "sessions.history"),
        (Gateway, "sessions.history"),
    ] {
        rows.push(deny(
            "webhook-reads-only",
            Ask::Hold(kind, action, WebhookIssue),
        ));
    }
    rows.push(allow(
        "webhook-reads-only",
        Ask::Hold(Integration, "machines.read", ProductIssue),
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
    for role in [Member, Admin] {
        rows.push(allow(
            "app-session-enters",
            Ask::Actor(
                Actor {
                    role,
                    ..app_actor()
                },
                "appCredential.enter",
                gateway(),
            ),
        ));
    }
    for refused in [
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

fn admits(right: PluginRight, (group, access): (Group, Access), reach: Reach) -> bool {
    right.covers().is_none_or(|held| {
        held.group == group
            && (held.access == access || held.access == Access::Change)
            && (held.reach == reach || held.reach == Reach::Everywhere)
    })
}

fn app_call_rows(rows: &mut Vec<Row<Ask>>) {
    let call = |actor: Actor, target: Target| Ask::Actor(actor, "appCredential.call", target);
    for right in PluginRight::ALL {
        for asked in PluginRight::ALL {
            let Some(AppMethodRight {
                group,
                access,
                reach,
            }) = asked.covers()
            else {
                assert_eq!(right.includes(asked), right == asked);
                continue;
            };
            let need = (group, access);
            assert_eq!(right.includes(asked), admits(right, need, reach));
            let row = if admits(right, need, reach) {
                allow
            } else {
                deny
            };
            rows.push(row(
                "app-calls-its-right",
                call(app_actor(), app_call(need, reach, &[right], &[])),
            ));
        }
        let Some(AppMethodRight {
            group,
            access,
            reach,
        }) = right.covers()
        else {
            continue;
        };
        let need = (group, access);
        let others: Vec<PluginRight> = PluginRight::ALL
            .into_iter()
            .filter(|other| !admits(*other, need, reach))
            .collect();
        rows.push(deny(
            "app-calls-its-right",
            call(app_actor(), app_call(need, reach, &others, &[])),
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
                "app-calls-its-right",
                call(refused, app_call(need, reach, &[right], &[])),
            ));
        }
        rows.push(deny(
            "app-method-without-a-right",
            call(
                app_actor(),
                Target {
                    call: Some(Box::new(AppCall {
                        method: "sessions.delete".to_owned(),
                        rights: vec![right],
                        need: None,
                        asks: vec![],
                        usage: None,
                    })),
                    ..gateway()
                },
            ),
        ));
    }
    rows.push(deny(
        "app-method-without-a-right",
        call(app_actor(), gateway()),
    ));
    let admin_app = Actor {
        role: Admin,
        ..app_actor()
    };
    let app_target = app_call(
        (Group::Usage, Access::Change),
        Reach::Everywhere,
        &[PluginRight::Everything],
        &[],
    );
    for grant in MANAGE {
        rows.push(allow(
            "app-admin-grant-follows-role",
            Ask::Actor(admin_app.clone(), grant, app_target.clone()),
        ));
        rows.push(deny(
            "app-admin-grant-follows-role",
            Ask::Actor(app_actor(), grant, app_target.clone()),
        ));
    }
    for grant in WORK {
        rows.push(allow(
            "app-admin-grant-follows-role",
            Ask::Actor(admin_app.clone(), grant, app_target.clone()),
        ));
        rows.push(allow(
            "app-admin-grant-follows-role",
            Ask::Actor(app_actor(), grant, app_target.clone()),
        ));
    }
    for grant in ["usage.manage", "sessions.read"] {
        rows.push(deny(
            "app-admin-grant-follows-role",
            Ask::Actor(admin_app.clone(), grant, gateway()),
        ));
        rows.push(deny(
            "app-admin-grant-follows-role",
            Ask::Actor(
                Actor {
                    issuance: IssuanceCause::AdminIssue,
                    ..admin_app.clone()
                },
                grant,
                app_target.clone(),
            ),
        ));
        rows.push(deny(
            "app-admin-grant-follows-role",
            Ask::Actor(
                Actor {
                    grants: vec![],
                    ..admin_app.clone()
                },
                grant,
                app_target.clone(),
            ),
        ));
    }
}

fn app_ask_rows(rows: &mut Vec<Row<Ask>>) {
    let call = |target: Target| Ask::Actor(app_actor(), "appCredential.call", target);
    for asked in ["environment", "linkedFiles"] {
        rows.push(deny(
            "app-asks-refused",
            call(app_call(
                CREATES_CHAT,
                Reach::Own,
                &PluginRight::ALL,
                &[asked],
            )),
        ));
    }
    let without = |left_out: PluginRight| {
        PluginRight::ALL
            .into_iter()
            .filter(|right| !right.includes(left_out))
            .collect::<Vec<_>>()
    };
    for reach in [Reach::Own, Reach::Everywhere] {
        for right in [
            PluginRight::SessionsChangeEverywhere,
            PluginRight::Everything,
        ] {
            rows.push(allow(
                "app-full-access",
                call(app_call(CREATES_CHAT, reach, &[right], &["fullAccess"])),
            ));
        }
    }
    for (rule, need, asked) in [
        (
            "app-saves-where-it-starts-chats",
            (Group::Artifacts, Access::Change),
            "startChat",
        ),
        ("app-lead-in-own-project", CREATES_ISSUE, "startLead"),
    ] {
        rows.push(allow(
            rule,
            call(app_call(
                need,
                Reach::Own,
                &[PluginRight::Everything],
                &[asked],
            )),
        ));
    }
    rows.push(deny(
        "app-full-access",
        call(app_call(
            CREATES_CHAT,
            Reach::Own,
            &without(PluginRight::SessionsChangeEverywhere),
            &["fullAccess"],
        )),
    ));
    let saves = |rights: &[PluginRight]| {
        let saves = (Group::Artifacts, Access::Change);
        call(app_call(saves, Reach::Everywhere, rights, &["startChat"]))
    };
    rows.push(allow(
        "app-saves-where-it-starts-chats",
        saves(&[
            PluginRight::ArtifactsChangeEverywhere,
            PluginRight::SessionsChangeEverywhere,
        ]),
    ));
    for missing in [
        PluginRight::ArtifactsChangeEverywhere,
        PluginRight::SessionsChangeEverywhere,
    ] {
        rows.push(deny(
            "app-saves-where-it-starts-chats",
            saves(&without(missing)),
        ));
    }
    let calls = |rights: &[PluginRight]| {
        call(app_call(
            STARTS_CALL,
            Reach::Everywhere,
            rights,
            &["startCall"],
        ))
    };
    rows.push(deny(
        "app-call-is-its-chats",
        call(app_call(
            STARTS_CALL,
            Reach::Everywhere,
            &PluginRight::ALL,
            &["startCall", "decisionsCall"],
        )),
    ));
    for chats in [
        PluginRight::SessionsChange,
        PluginRight::SessionsChangeEverywhere,
    ] {
        rows.push(allow(
            "app-call-changes-chats",
            calls(&[PluginRight::VoiceChangeEverywhere, chats]),
        ));
    }
    for rights in [
        &[PluginRight::VoiceChangeEverywhere][..],
        &[
            PluginRight::VoiceChangeEverywhere,
            PluginRight::SessionsReadEverywhere,
        ],
        &without(PluginRight::VoiceChangeEverywhere),
    ] {
        rows.push(deny("app-call-changes-chats", calls(rights)));
    }
    for chats in [
        PluginRight::SessionsChange,
        PluginRight::SessionsChangeEverywhere,
    ] {
        rows.push(allow(
            "app-lead-in-own-project",
            call(app_call(
                CREATES_ISSUE,
                Reach::Own,
                &[PluginRight::IssuesChange, chats],
                &["startLead"],
            )),
        ));
    }
    rows.push(deny(
        "app-lead-in-own-project",
        call(app_call(
            CREATES_ISSUE,
            Reach::Everywhere,
            &PluginRight::ALL,
            &["startLead"],
        )),
    ));
    for rights in [
        &[
            PluginRight::IssuesChange,
            PluginRight::SessionsReadEverywhere,
        ][..],
        &[PluginRight::SessionsChange, PluginRight::IssuesRead][..],
    ] {
        rows.push(deny(
            "app-lead-in-own-project",
            call(app_call(CREATES_ISSUE, Reach::Own, rights, &["startLead"])),
        ));
    }
    for reach in [Reach::Own, Reach::Everywhere] {
        let naming = |chats: PluginRight| {
            call(app_call(
                CREATES_ISSUE,
                reach,
                &[PluginRight::IssuesChangeEverywhere, chats],
                &["namedChat"],
            ))
        };
        for chats in [
            PluginRight::SessionsChange,
            PluginRight::SessionsChangeEverywhere,
        ] {
            rows.push(allow("app-names-a-chat-it-may-send-to", naming(chats)));
        }
        rows.push(deny(
            "app-names-a-chat-it-may-send-to",
            naming(PluginRight::SessionsReadEverywhere),
        ));
    }
}

fn app_tab_rows(rows: &mut Vec<Row<Ask>>) {
    let call = |rights: &[PluginRight], asks: &[&str]| {
        Ask::Actor(
            app_actor(),
            "appCredential.call",
            app_call((Group::Window, Access::Change), Reach::Own, rights, asks),
        )
    };
    let opens = |right: &PluginRight| right.includes(PluginRight::WindowChange);
    for right in PluginRight::ALL {
        for asks in [&["webPage"][..], &[]] {
            let row = if opens(&right) { allow } else { deny };
            rows.push(row("app-opens-its-tabs", call(&[right], asks)));
        }
    }
    rows.push(deny(
        "app-opens-its-tabs",
        call(&PluginRight::ALL, &["otherChat"]),
    ));
    for need in [CREATES_CHAT, CREATES_ISSUE] {
        rows.push(deny(
            "app-opens-its-tabs",
            Ask::Actor(
                app_actor(),
                "appCredential.call",
                app_call(
                    need,
                    Reach::Own,
                    &[PluginRight::SessionsChange, PluginRight::IssuesChange],
                    &["webPage"],
                ),
            ),
        ));
    }
}

fn app_use_rows(rows: &mut Vec<Row<Ask>>) {
    let using = |target: Target| Ask::Actor(app_actor(), "appCredential.use", target);
    rows.push(allow(
        "app-within-limits",
        using(app_use(AppCall::CREATES, 9_999, 0, false)),
    ));
    rows.push(deny(
        "app-within-limits",
        using(app_use(AppCall::CREATES, 10_000, 0, false)),
    ));
    rows.push(allow(
        "app-within-limits",
        using(app_use("sessions.get", 10_000, 0, false)),
    ));
    rows.push(allow(
        "app-within-limits",
        using(app_use(AppCall::SENDS, 0, 31, true)),
    ));
    rows.push(deny(
        "app-within-limits",
        using(app_use(AppCall::SENDS, 0, 32, true)),
    ));
    rows.push(allow(
        "app-within-limits",
        using(app_use(AppCall::SENDS, 0, 32, false)),
    ));
    rows.push(deny(
        "app-within-limits",
        using(app_call(CREATES_CHAT, Reach::Own, &PluginRight::ALL, &[])),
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
                app_use("sessions.get", 0, 0, false),
            ),
        ));
    }
}

fn standing_rows(rows: &mut Vec<Row<Ask>>) {
    use nessa_auth::application::ports::PersonStanding::{
        NotAPerson, Removed, Suspended, Unlisted,
    };
    for standing in [Suspended, Removed, Unlisted, NotAPerson] {
        let mut who = actor(Member, &["machines.read", "agents.read"]);
        who.standing = standing;
        rows.push(deny(
            &format!("human with standing {} denied", standing.as_str()),
            Ask::Actor(who, "machines.read", gateway()),
        ));
    }
    for kind in [Integration, Gateway] {
        let mut who = actor(Member, &["machines.read", "agents.read"]);
        who.principal_kind = kind;
        who.standing = NotAPerson;
        rows.push(allow(
            &format!("{kind:?} with not_a_person allowed"),
            Ask::Actor(who, "machines.read", gateway()),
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
        ..actor(Member, &["organization.visit"])
    };
    rows.push(deny(
        "paired-device-refused-visitor-statement",
        Ask::Actor(paired_visitor, "organization.visit", gateway()),
    ));
}

fn table() -> Vec<Row<Ask>> {
    let mut rows = Vec::new();
    granted_rows(&mut rows);
    account_rows(&mut rows);
    messages_rows(&mut rows);
    app_issue_rows(&mut rows);
    hold_rows(&mut rows);
    issue_rows(&mut rows);
    session_rows(&mut rows);
    app_call_rows(&mut rows);
    app_ask_rows(&mut rows);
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
fn spec_appright_002_an_app_calls_what_its_rights_name_and_nothing_else() {
    holds("app-calls-its-right");
}

#[test]
fn spec_appright_001_a_method_that_names_no_right_is_not_an_apps() {
    holds("app-method-without-a-right");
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
fn spec_apptab_001_an_app_opens_only_pages_and_its_own_projects_tabs_with_workspace_change() {
    holds("app-opens-its-tabs");
}

#[test]
fn spec_plugin_003_an_app_starts_a_lead_only_in_its_own_project_with_issues_and_chats() {
    holds("app-lead-in-own-project");
}

#[test]
fn spec_appright_010_an_app_saves_in_another_project_only_where_it_starts_chats() {
    holds("app-saves-where-it-starts-chats");
}

#[test]
fn spec_appchats_003_only_an_app_that_changes_every_chat_starts_one_at_full_access() {
    holds("app-full-access");
}

#[test]
fn spec_authz_006_app_admin_grant_follows_role() {
    holds("app-admin-grant-follows-role");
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
    let invalid = vec![
        unguarded("app_credential.owner_only", "ownerMembershipId"),
        unguarded("nessa_account.its_person_only", "accountPerson"),
        unguarded("messages.their_person_only", "ownerMembershipId"),
        unguarded("app_call.shape", "appAsks"),
        unguarded("app_call.shape", "appRights"),
        unguarded("app_call.right", "appRights"),
        unguarded("app_call.right", "appGroup"),
        unguarded("app_call.right", "appAccess"),
        unguarded("app_call.right", "appReach"),
        unguarded("app_use.limits", "appMethod"),
        unguarded("app_use.limits", "appConversations"),
        unguarded("app_use.limits", "appRunning"),
        unguarded("app_use.limits", "appStartsRun"),
    ];
    let either_role = r#"(principal.role == "member" || principal.role == "admin")"#;
    let equivalent = [
        ("work.permission", dropped(either_role), ROLE_CLOSED),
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
