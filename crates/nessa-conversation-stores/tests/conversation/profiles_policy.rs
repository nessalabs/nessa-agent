use super::*;
use crate::application::{ConnectorFact, ProfileFact};
use nessa_auth_ports::{domain::AppNamespace, domain::GroupId, domain::Owner, domain::OwnerRef};

const PERMITS_EVERYTHING: &str = r#"
@id("widened")
permit (principal, action, resource);
"#;

fn grouped() -> CedarConversationAccessPolicy {
    policy().with_groups(std::sync::Arc::new(Closures))
}

fn widened() -> CedarConversationAccessPolicy {
    let policies = [POLICIES.join("\n"), PERMITS_EVERYTHING.to_owned()].join("\n");
    CedarConversationAccessPolicy::from_sources(SCHEMA, &policies)
        .unwrap()
        .with_groups(std::sync::Arc::new(Closures))
}

fn group(name: &str) -> OwnerRef {
    OwnerRef::Group(GroupId::new(name).unwrap())
}

fn person_ref(name: &str) -> OwnerRef {
    OwnerRef::Person(principal(name))
}

fn as_person<'a>(
    org: &'a OrganizationId,
    who: &'a PrincipalId,
    action: AccessAction,
    resource: AccessResource<'a>,
    request: RequestShape<'a>,
) -> AccessAsk<'a> {
    AccessAsk {
        subject: AccessSubject::Person {
            organization: org,
            principal: who,
            app_namespace: &AppNamespace::DEFAULT,
        },
        action,
        resource,
        held: None,
        request,
        target: None,
    }
}

fn profile_resource<'a>(
    org: &'a OrganizationId,
    owner: &'a OwnerRef,
    owner_is_root: bool,
) -> AccessResource<'a> {
    AccessResource::Profile {
        organization: org,
        owner,
        owner_is_root,
    }
}

fn decision_policies(decision: &AccessDecision) -> Vec<String> {
    match decision {
        AccessDecision::Allow { policies } => policies.clone(),
        AccessDecision::Deny(AccessDenial::Forbidden { policies }) => policies.clone(),
        AccessDecision::Deny(_) => Vec::new(),
    }
}

#[test]
fn spec_tprof_004_read_policy() {
    let policy = grouped();
    let org = organization("org");
    let (team, other, root) = (group("team"), group("other"), group("root"));
    for (who, owner, is_root, expected) in [
        ("owner", &team, false, true),
        ("owner", &other, false, false),
        ("kai", &team, false, false),
        ("kai", &root, true, true),
    ] {
        let who = principal(who);
        let decision = policy.evaluate(&as_person(
            &org,
            &who,
            AccessAction::ProfileRead,
            profile_resource(&org, owner, is_root),
            RequestShape::default(),
        ));
        assert_eq!(allowed(&decision), expected, "{who:?} {owner:?}");
    }
    let kai = principal("kai");
    for action in [AccessAction::ProfileRead, AccessAction::ConnectorRead] {
        let resource = match action {
            AccessAction::ProfileRead => profile_resource(&org, &other, false),
            _ => AccessResource::Connector {
                organization: &org,
                id: "cn_aaaaaaaaaa",
                owner: &other,
                owner_is_root: false,
                kind: "remote_mcp",
            },
        };
        let admin = RequestShape {
            actor_role: Some(nessa_auth_ports::domain::MembershipRole::Admin),
            ..RequestShape::default()
        };
        assert!(
            allowed(&policy.evaluate(&as_person(&org, &kai, action, resource, admin))),
            "an admin reads every team's {action:?}"
        );
    }
    let foreign = organization("elsewhere");
    let who = principal("owner");
    assert!(!allowed(&policy.evaluate(&as_person(
        &foreign,
        &who,
        AccessAction::ProfileRead,
        profile_resource(&org, &team, false),
        RequestShape::default(),
    ))));
}

#[test]
fn spec_tprof_004_manage_policy() {
    let policy = grouped();
    let org = organization("org");
    let (team, root) = (group("team"), group("root"));
    for (who, owner, is_root, role, expected) in [
        ("owner", &team, false, None, true),
        ("owner", &root, true, None, false),
        ("owner", &root, true, Some(MembershipRole::Member), false),
        ("kai", &root, true, Some(MembershipRole::Admin), true),
        ("kai", &team, false, None, false),
    ] {
        let who = principal(who);
        for action in [AccessAction::ProfileManage, AccessAction::ConnectorManage] {
            let resource = match action {
                AccessAction::ProfileManage => profile_resource(&org, owner, is_root),
                _ => AccessResource::Connector {
                    organization: &org,
                    id: "cn_aaaaaaaaaa",
                    owner,
                    owner_is_root: is_root,
                    kind: "remote_mcp",
                },
            };
            let decision = policy.evaluate(&as_person(
                &org,
                &who,
                action,
                resource,
                RequestShape {
                    actor_role: role,
                    ..RequestShape::default()
                },
            ));
            assert_eq!(allowed(&decision), expected, "{action:?} {who:?} {owner:?}");
        }
    }
}

#[test]
fn spec_tprof_007_attach_policy() {
    let org = organization("org");
    let (team, other, root, own) = (
        group("team"),
        group("other"),
        group("root"),
        person_ref("owner"),
    );
    let who = principal("owner");
    for (connector_owner, connector_root, expected) in [
        (&team, false, true),
        (&root, true, true),
        (&other, false, false),
        (&own, false, false),
    ] {
        let fact = ConnectorFact {
            id: "cn_aaaaaaaaaa",
            owner: connector_owner,
            owner_is_root: connector_root,
        };
        let ask = as_person(
            &org,
            &who,
            AccessAction::ConnectorAttach,
            profile_resource(&org, &team, false),
            RequestShape {
                connector: Some(fact),
                ..RequestShape::default()
            },
        );
        assert_eq!(
            allowed(&grouped().evaluate(&ask)),
            expected,
            "{connector_owner:?}"
        );
    }
    let fact = ConnectorFact {
        id: "cn_aaaaaaaaaa",
        owner: &own,
        owner_is_root: false,
    };
    let ask = as_person(
        &org,
        &who,
        AccessAction::ConnectorAttach,
        profile_resource(&org, &team, false),
        RequestShape {
            connector: Some(fact),
            ..RequestShape::default()
        },
    );
    let decision = widened().evaluate(&ask);
    assert!(!allowed(&decision));
    assert_eq!(
        decision_policies(&decision),
        ["profile.no_person_connector"]
    );
}

fn chat_resource(owner: &Owner, deleted: bool) -> AccessResource<'_> {
    AccessResource::Conversation {
        id: None,
        owner,
        app_namespace: &AppNamespace::DEFAULT,
        deleted,
        created_by: None,
        project_lead: None,
        asked_of: None,
        agent: None,
        made_for: None,
        full_access: false,
        decision_helper: false,
    }
}

#[test]
fn spec_tprof_003_bind_policy() {
    let policy = grouped();
    let org = organization("org");
    let who = principal("owner");
    let (team, other, root) = (group("team"), group("other"), group("root"));
    let chat = Owner::new(org.clone(), team.clone());
    let personal = Owner::person(org.clone(), who.clone());
    for (owner, deleted, profile_owner, profile_root, expected) in [
        (&chat, false, &team, false, true),
        (&chat, false, &root, true, true),
        (&chat, false, &other, false, false),
        (&personal, false, &team, false, false),
        (&chat, true, &team, false, false),
    ] {
        let fact = ProfileFact {
            owner: profile_owner,
            owner_is_root: profile_root,
            connectors: &[],
        };
        let ask = as_person(
            &org,
            &who,
            AccessAction::SetProfile,
            chat_resource(owner, deleted),
            RequestShape {
                profile: Some(fact),
                ..RequestShape::default()
            },
        );
        assert_eq!(
            allowed(&policy.evaluate(&ask)),
            expected,
            "{profile_owner:?}"
        );
    }
    let outsider = principal("kai");
    let fact = ProfileFact {
        owner: &team,
        owner_is_root: false,
        connectors: &[],
    };
    let ask = as_person(
        &org,
        &outsider,
        AccessAction::SetProfile,
        chat_resource(&chat, false),
        RequestShape {
            profile: Some(fact),
            ..RequestShape::default()
        },
    );
    assert!(!allowed(&policy.evaluate(&ask)));
    let steer = |owner| {
        policy.evaluate(&as_person(
            &org,
            &who,
            AccessAction::Steer,
            chat_resource(owner, false),
            RequestShape::default(),
        ))
    };
    assert!(allowed(&steer(&chat)));
    assert!(!allowed(&steer(&personal)));
}

#[test]
fn spec_tturn_001_a_person_chooses_no_runtime_in_a_team_chat() {
    let policy = grouped();
    let org = organization("org");
    let who = principal("owner");
    let chat = Owner::new(org.clone(), group("team"));
    let personal = Owner::person(org.clone(), who.clone());
    let choose = |owner, team_profiles| {
        allowed(&policy.evaluate(&as_person(
            &org,
            &who,
            AccessAction::ChooseRuntime,
            chat_resource(owner, false),
            RequestShape {
                team_profiles,
                ..RequestShape::default()
            },
        )))
    };
    assert!(!choose(&chat, true));
    assert!(choose(&chat, false));
    assert!(choose(&personal, true));
    assert!(choose(&personal, false));
}

#[test]
fn spec_tprof_007_use_policy() {
    let org = organization("org");
    let who = principal("owner");
    let (team, other, own) = (group("team"), group("other"), person_ref("owner"));
    let attached = ["cn_aaaaaaaaaa"];
    let use_in = |owner: &'_ OwnerRef,
                  connectors: &'_ [&'_ str],
                  chat: Option<&'_ OwnerRef>,
                  policy: &CedarConversationAccessPolicy| {
        let fact = ProfileFact {
            owner: &team,
            owner_is_root: false,
            connectors,
        };
        policy.evaluate(&AccessAsk {
            subject: AccessSubject::AgentTurn {
                organization: &org,
                principal: &who,
                owner_initiated: true,
                conversation: "00000000-0000-4000-8000-000000000001",
                is_helper: false,
            },
            action: AccessAction::ConnectorUse,
            resource: AccessResource::Connector {
                organization: &org,
                id: "cn_aaaaaaaaaa",
                owner,
                owner_is_root: false,
                kind: "remote_mcp",
            },
            held: None,
            request: RequestShape {
                profile: Some(fact),
                chat_owner: chat,
                ..RequestShape::default()
            },
            target: None,
        })
    };
    let use_ask =
        |owner: &'_ OwnerRef, connectors: &'_ [&'_ str], policy: &CedarConversationAccessPolicy| {
            use_in(owner, connectors, Some(&team), policy)
        };
    let policy = grouped();
    assert!(
        !allowed(&use_in(&team, &attached, None, &policy)),
        "a use names the chat it is for"
    );
    assert!(
        !allowed(&use_in(&team, &attached, Some(&other), &policy)),
        "a connector of another team is not this chat's"
    );
    assert!(
        !allowed(&use_in(&team, &attached, Some(&own), &policy)),
        "a person's chat uses no team connector"
    );
    assert!(allowed(&use_ask(&team, &attached, &policy)));
    assert!(!allowed(&use_ask(&team, &[], &policy)));
    assert!(!allowed(&use_ask(&other, &attached, &policy)));
    assert!(!allowed(&use_ask(&own, &attached, &policy)));
    let decision = use_ask(&own, &attached, &widened());
    assert!(!allowed(&decision));
    assert_eq!(
        decision_policies(&decision),
        ["team_chat.no_person_connector"]
    );
}

#[test]
fn spec_tprof_006_every_creation_path() {
    let org = organization("org");
    let who = principal("owner");
    let person = Owner::person(org.clone(), who.clone());
    let team = Owner::new(org.clone(), group("team"));
    for hosted in [false, true] {
        for permissive in [false, true] {
            let base = if permissive { widened() } else { grouped() };
            let policy = if hosted { base.hosted() } else { base };
            for (action, owner, person_owned) in [
                (AccessAction::ChannelCreate, &person, true),
                (AccessAction::OwnerTransfer, &person, true),
                (AccessAction::ChannelCreate, &team, false),
                (AccessAction::OwnerTransfer, &team, false),
            ] {
                let decision = policy.evaluate(&as_person(
                    &org,
                    &who,
                    action,
                    AccessResource::Catalogue {
                        owner,
                        app_namespace: &AppNamespace::DEFAULT,
                    },
                    RequestShape::default(),
                ));
                if hosted && person_owned {
                    assert_eq!(decision_policies(&decision), ["hosted.no_person_owner"]);
                    assert!(!allowed(&decision));
                } else {
                    assert!(allowed(&decision), "{action:?} {owner:?} hosted {hosted}");
                }
            }
            for action in [AccessAction::Act, AccessAction::AttachmentKeep] {
                let act = |owner| {
                    policy.evaluate(&as_person(
                        &org,
                        &who,
                        action,
                        chat_resource(owner, false),
                        RequestShape::default(),
                    ))
                };
                let decision = act(&person);
                if hosted {
                    assert_eq!(
                        decision_policies(&decision),
                        ["hosted.no_person_conversation"]
                    );
                } else {
                    assert!(allowed(&decision));
                }
                assert!(allowed(&act(&team)));
            }
        }
    }
}
