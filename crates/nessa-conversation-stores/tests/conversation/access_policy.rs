//! Conversation access as Cedar decides it: the checked-in bundle
//! validates, every rule allows what it names and nothing past it, a
//! refusal says which rule made it, anything the adapter cannot decide is
//! refused, and each rule answers as its truth table below says, across
//! every combination of who asks, whose conversation it is, whether it was
//! deleted, the role held and what a request carries. The tables were
//! written from the Rust the rules replaced (ADR 803 step 3) and pin that
//! behaviour now that the Rust is gone.
use super::*;
use crate::application::{
    AccessAction, AgentBilling, AgentBillings, CompanionOf, OwnerAccess, PairedAccess, PairedParty,
    PairedRefusal, ThreadAccess,
};
use crate::domain::Creation;
use crate::domain::{
    Conversation, ConversationDeletion, ConversationRefusal, Setting, SettingLevel,
};
use nessa_agent_domain::agent_execution::executions::{
    AgentSource, ExecutionId, GrantInitiator, Initiator, SharedInitiator,
};
use nessa_auth::application::app_credential::{AppReach, AppReaches, AppRights};
use nessa_auth::application::resource_shares::ShareRole;
use nessa_auth::domain::{
    Action, Grant, MembershipRole, OrganizationId, PrincipalId, Resource, ResourceId,
};
use nessa_conversation_core::ConversationId;
use nessa_session_view::domain::{ConversationApprovalMode, ConversationModelId};
use nessa_session_view::view::DecisionActor;
use nessa_types::agents::AgentId;
use nessa_types::app_identity::ExtensionAppId;
use nessa_types::app_rights::PluginRight;
use std::sync::atomic::{AtomicUsize, Ordering};

#[test]
fn paired_list_catalogue_admission_matches_its_device_and_scope() {
    let policy = policy();
    let org = organization("org");
    let owner = principal("owner");
    let resource = AccessResource::Catalogue {
        owner: &nessa_auth::domain::Owner::person(org.clone(), owner.clone()),
        app_namespace: &nessa_auth::domain::AppNamespace::DEFAULT,
    };
    for (org, binding_owner) in PEOPLE {
        for signed_in_as in [binding_owner, "gateway:peer"] {
            for held in ROLES {
                let facts = Paired {
                    org,
                    signed_in_as,
                    binding_owner,
                    held,
                    request: RequestShape::default(),
                };
                assert_eq!(
                    allowed(&paired(&policy, AccessAction::List, resource, &facts)),
                    (org, binding_owner) == ("org", "owner") && signed_in_as == binding_owner
                );
            }
        }
    }
}

#[test]
fn paired_list_candidates_reuse_decisions_only_for_matching_facts() {
    struct Counted {
        policy: CedarConversationAccessPolicy,
        calls: AtomicUsize,
    }
    impl ConversationAccessPolicyEvaluator for Counted {
        fn evaluate(&self, ask: &AccessAsk<'_>) -> AccessDecision {
            self.calls.fetch_add(1, Ordering::Relaxed);
            self.policy.evaluate(ask)
        }
    }
    let policy = Counted {
        policy: policy(),
        calls: AtomicUsize::new(0),
    };
    let (org, owner) = (organization("org"), principal("owner"));
    let access = PairedAccess::new(
        &policy,
        PairedParty {
            organization: &org,
            signed_in_as: &owner,
            binding_owner: &owner,
            receiver: "phone",
        },
    );
    let live = conversation("org", "owner", false);
    let foreign = conversation("other", "owner", false);
    let another_owner = conversation("org", "other", false);
    let deleted = conversation("org", "owner", true);
    let read = Some(Capabilities::read());
    assert_eq!(
        access
            .allows_each(
                AccessAction::Read,
                [
                    (&live, read),
                    (&live, read),
                    (&foreign, read),
                    (&live, None),
                    (&deleted, read),
                    (&another_owner, read),
                    (&live, Some(Capabilities::comment())),
                ]
            )
            .unwrap(),
        [true, true, false, false, false, false, true]
    );
    assert_eq!(policy.calls.load(Ordering::Relaxed), 6);
}

#[test]
fn rules_that_differ_are_known_by_another_name() {
    let (all, fewer) = (POLICIES.join("\n"), POLICIES[1..].join("\n"));
    let built = |rules: &str| {
        let policy = CedarConversationAccessPolicy::from_sources(SCHEMA, rules).unwrap();
        policy.built_from().to_owned()
    };
    assert_eq!(built(&all), policy().built_from());
    assert_ne!(built(&all), built(&fewer));
    assert!(!built(&fewer).is_empty());
}

fn policy() -> CedarConversationAccessPolicy {
    CedarConversationAccessPolicy::new().expect("the checked-in access policy validates")
}

fn organization(name: &str) -> OrganizationId {
    OrganizationId::new(name).unwrap()
}

fn principal(name: &str) -> PrincipalId {
    PrincipalId::new(name).unwrap()
}

/// `owner`'s conversation in `org`, deleted or not.
fn conversation(org: &str, owner: &str, deleted: bool) -> Conversation {
    let live = Conversation::new(
        ConversationId::new("00000000-0000-4000-8000-000000000001").unwrap(),
        Creation::new(
            nessa_auth::domain::Owner::person(organization(org), principal(owner)),
            principal(owner),
            "panel".into(),
            "create".into(),
            1,
        )
        .unwrap(),
        AgentId::CLAUDE,
        ConversationModelId::new("test-model").unwrap(),
        ConversationApprovalMode::Ask,
    );
    if deleted {
        live.deleted(
            ConversationDeletion::new(
                organization(org),
                principal(owner),
                "panel".into(),
                "delete".into(),
                2,
            )
            .unwrap(),
        )
        .unwrap()
    } else {
        live
    }
}

fn allowed_by(decision: &AccessDecision) -> Option<&[String]> {
    match decision {
        AccessDecision::Allow { policies } => Some(policies),
        AccessDecision::Deny(_) => None,
    }
}

fn allowed(decision: &AccessDecision) -> bool {
    allowed_by(decision).is_some()
}

/// A person's `action` on `conversation`.
fn person(
    policy: &CedarConversationAccessPolicy,
    action: AccessAction,
    conversation: &Conversation,
    org: &str,
    who: &str,
) -> AccessDecision {
    let (org, who) = (organization(org), principal(who));
    policy.evaluate(&AccessAsk::person(action, conversation, &org, &who))
}

/// A paired reader's question, with every fact a test may vary.
struct Paired<'a> {
    org: &'a str,
    signed_in_as: &'a str,
    binding_owner: &'a str,
    held: Option<Capabilities>,
    request: RequestShape<'a>,
}

impl Default for Paired<'_> {
    /// A device of `owner` in `org` holding a Read grant, sending text.
    fn default() -> Self {
        Self {
            org: "org",
            signed_in_as: "owner",
            binding_owner: "owner",
            held: Some(Capabilities::read()),
            request: RequestShape::default(),
        }
    }
}

fn paired(
    policy: &CedarConversationAccessPolicy,
    action: AccessAction,
    resource: AccessResource<'_>,
    facts: &Paired<'_>,
) -> AccessDecision {
    let (org, signed_in_as, binding_owner) = (
        organization(facts.org),
        principal(facts.signed_in_as),
        principal(facts.binding_owner),
    );
    policy.evaluate(&AccessAsk {
        subject: AccessSubject::PairedReader {
            organization: &org,
            signed_in_as: &signed_in_as,
            binding_owner: &binding_owner,
            receiver: "receiver-1",
        },
        action,
        resource,
        held: facts.held,
        request: facts.request,
        target: None,
    })
}

fn on(conversation: &Conversation) -> AccessResource<'_> {
    AccessResource::of(conversation)
}

fn gateway() -> Resource {
    Resource::new(organization("org"), ResourceId::new("gateway").unwrap())
}

fn grant(action: &str, resource: Resource) -> Grant {
    Grant::new(Action::new(action).unwrap(), resource)
}

/// The owner's share of `conversation` with a target bound in `target_org`
/// to `target_owner`, holding `grants`.
fn share(
    policy: &CedarConversationAccessPolicy,
    conversation: &Conversation,
    who: &str,
    target_org: &str,
    target_owner: &str,
    grants: &[Grant],
) -> AccessDecision {
    let (org, who) = (organization("org"), principal(who));
    let (target_org, target_owner, gateway) =
        (organization(target_org), principal(target_owner), gateway());
    policy.evaluate(&AccessAsk {
        target: Some(ShareTarget {
            organization: &target_org,
            binding_owner: &target_owner,
            grants,
            gateway: &gateway,
        }),
        ..AccessAsk::person(AccessAction::Share, conversation, &org, &who)
    })
}

#[test]
fn the_checked_in_bundle_validates_and_names_every_action() {
    let policy = policy();
    // Every action the port names is one the schema declares: a request for
    // it is decided, never refused as unavailable.
    let live = conversation("org", "owner", false);
    let (org, owner) = (organization("org"), principal("owner"));
    let team =
        nessa_auth::domain::OwnerRef::Group(nessa_auth::domain::GroupId::new("team").unwrap());
    for action in AccessAction::ALL {
        let resource = match action {
            AccessAction::List
            | AccessAction::Write
            | AccessAction::ChannelCreate
            | AccessAction::ChannelList
            | AccessAction::TerminalUse
            | AccessAction::WorkflowsStartDue => AccessResource::Catalogue {
                owner: &nessa_auth::domain::Owner::person(org.clone(), owner.clone()),
                app_namespace: &nessa_auth::domain::AppNamespace::DEFAULT,
            },
            AccessAction::ChannelUse
            | AccessAction::ChannelRead
            | AccessAction::ChannelSettings
            | AccessAction::RuleChange
            | AccessAction::HelperNotesWrite => AccessResource::Channel {
                id: None,
                owner: &nessa_auth::domain::Owner::person(org.clone(), owner.clone()),
                made_for: None,
            },
            AccessAction::WorkspaceRead | AccessAction::WorkspaceControl => {
                AccessResource::Workspace {
                    organization: &org,
                    owner: &owner,
                }
            }
            AccessAction::ArtifactEdit
            | AccessAction::ArtifactArrange
            | AccessAction::ArtifactDelete
            | AccessAction::ArtifactLink
            | AccessAction::ArtifactUnlink => AccessResource::Artifact {
                owner: &nessa_auth::domain::Owner::person(org.clone(), owner.clone()),
                app_namespace: &nessa_auth::domain::AppNamespace::DEFAULT,
            },
            AccessAction::LibraryRead | AccessAction::LibraryEdit => AccessResource::Library {
                owner: &nessa_auth::domain::Owner::person(org.clone(), owner.clone()),
                app_namespace: &nessa_auth::domain::AppNamespace::DEFAULT,
            },
            AccessAction::CloseCreated => AccessResource::created(&live, Some("creator")),
            AccessAction::SettingChange => AccessResource::Setting {
                organization: &org,
                owner: &owner,
                setting: Setting::Access,
            },
            AccessAction::ProfileRead
            | AccessAction::ProfileManage
            | AccessAction::ConnectorAttach => AccessResource::Profile {
                organization: &org,
                owner: &team,
                owner_is_root: false,
            },
            AccessAction::ConnectorRead
            | AccessAction::ConnectorManage
            | AccessAction::ConnectorUse => AccessResource::Connector {
                organization: &org,
                id: "cn_aaaaaaaaaa",
                owner: &team,
                owner_is_root: false,
                kind: "remote_mcp",
            },
            _ => on(&live),
        };
        let subject = match action {
            AccessAction::ConnectorUse
            | AccessAction::AgentTools
            | AccessAction::ReadTurns
            | AccessAction::AskOwner
            | AccessAction::RequestAccess
            | AccessAction::CloseCreated
            | AccessAction::StartThread
            | AccessAction::PublishFile
            | AccessAction::PlanWrite
            | AccessAction::Post
            | AccessAction::AppRecordsRead
            | AccessAction::AppRecordsChange
            | AccessAction::AppMachinesRead
            | AccessAction::AppMachinesUse
            | AccessAction::WorkflowsRead
            | AccessAction::WorkflowsChange
            | AccessAction::ProjectRulesRead
            | AccessAction::DecisionScreen
            | AccessAction::HelperContextRead
            | AccessAction::ReadProject
            | AccessAction::MessageProject
            | AccessAction::HelperNotesWrite => AccessSubject::AgentTurn {
                organization: &org,
                principal: &owner,
                owner_initiated: true,
                conversation: "creator",
                is_helper: matches!(
                    action,
                    AccessAction::DecisionScreen
                        | AccessAction::HelperContextRead
                        | AccessAction::HelperNotesWrite
                ),
            },
            AccessAction::ReviewNotice => AccessSubject::ReviewRecipient {
                organization: &org,
                principal: &owner,
                membership: MembershipRole::Member,
                app_namespace: &nessa_auth::domain::AppNamespace::DEFAULT,
            },
            AccessAction::NoteDeliver => AccessSubject::GrantHolder {
                receiver: "receiver-1",
            },
            AccessAction::CatalogueEntry
            | AccessAction::Comment
            | AccessAction::Drive
            | AccessAction::Write => AccessSubject::PairedReader {
                organization: &org,
                signed_in_as: &owner,
                binding_owner: &owner,
                receiver: "receiver-1",
            },
            _ => AccessSubject::Person {
                organization: &org,
                principal: &owner,
                app_namespace: &nessa_auth::domain::AppNamespace::DEFAULT,
            },
        };
        let decision = policy.evaluate(&AccessAsk {
            subject,
            action,
            resource,
            held: None,
            request: RequestShape::default(),
            target: None,
        });
        assert_ne!(
            decision,
            AccessDecision::Deny(AccessDenial::Unavailable),
            "{}",
            action.name()
        );
    }
}

#[test]
fn a_setting_changes_as_far_as_its_level_lets_who_asks() {
    let policy = policy();
    let (org, elsewhere, owner, other) = (
        organization("org"),
        organization("elsewhere"),
        principal("owner"),
        principal("other"),
    );
    let person = |organization, principal| AccessSubject::Person {
        organization,
        principal,
        app_namespace: &nessa_auth::domain::AppNamespace::DEFAULT,
    };
    let turn = |organization, principal, owner_initiated| AccessSubject::AgentTurn {
        organization,
        principal,
        owner_initiated,
        conversation: "thread",
        is_helper: false,
    };
    let change = |subject, setting| {
        policy.evaluate(&AccessAsk {
            subject,
            action: AccessAction::SettingChange,
            resource: AccessResource::Setting {
                organization: &org,
                owner: &owner,
                setting,
            },
            held: None,
            request: RequestShape::default(),
            target: None,
        })
    };
    for setting in Setting::ALL {
        let name = setting.as_str();
        // The owner, on their own surface, changes every level.
        assert_eq!(
            allowed_by(&change(person(&org, &owner), setting)),
            Some(&["owner.setting_change".to_owned()][..]),
            "{name}"
        );
        // A turn the owner started changes only what an agent may.
        let agent = change(turn(&org, &owner, true), setting);
        if setting.level() == SettingLevel::AgentChanges {
            assert_eq!(
                allowed_by(&agent),
                Some(&["agent.setting_change".to_owned()][..]),
                "{name}"
            );
        } else {
            assert_eq!(
                agent,
                AccessDecision::Deny(AccessDenial::NotPermitted),
                "{name}"
            );
        }
        // Nobody else, and no turn the owner did not start.
        for refused in [
            person(&org, &other),
            person(&elsewhere, &owner),
            turn(&org, &owner, false),
            turn(&org, &other, true),
            turn(&elsewhere, &owner, true),
        ] {
            assert!(!allowed(&change(refused, setting)), "{name} {refused:?}");
        }
        // The helper callers use answers the same, rule and all.
        assert_eq!(
            crate::application::setting_change(
                &policy,
                turn(&org, &owner, true),
                &org,
                &owner,
                setting
            ),
            agent,
            "{name}"
        );
    }
    // Every level has a setting, and raising access is never an agent's.
    for level in SettingLevel::ALL {
        assert!(
            Setting::ALL.iter().any(|setting| setting.level() == level),
            "{}",
            level.as_str()
        );
    }
    assert_eq!(Setting::Access.level(), SettingLevel::RaisesAccess);
    assert_eq!(Setting::ReplyStyle.level(), SettingLevel::AgentChanges);
    assert_eq!(Setting::VoiceKey.level(), SettingLevel::OwnerTypes);
    assert_eq!(Setting::McpServers.level(), SettingLevel::AgentFills);
}

/// `ALL` lists each setting and level once, in order. The matches below
/// have no default arm, so a new variant does not compile until it is given
/// a place here, and a place past the end of `ALL` fails the length check.
#[test]
fn every_setting_and_level_is_listed_once() {
    let place = |setting: Setting| match setting {
        Setting::ReplyStyle => 0,
        Setting::StepAgents => 1,
        Setting::Model => 2,
        Setting::UsageLimitAutoContinue => 3,
        Setting::McpServers => 4,
        Setting::ChannelCoordinator => 5,
        Setting::ChannelPlacement => 6,
        Setting::Devices => 7,
        Setting::CloudRuntime => 8,
        Setting::VoiceKey => 9,
        Setting::GitHub => 10,
        Setting::Credentials => 11,
        Setting::McpSignIn => 12,
        Setting::Access => 13,
        Setting::PermissionRules => 14,
        Setting::AppTrust => 15,
        Setting::Shares => 16,
        Setting::Linking => 17,
        Setting::AgentHooks => 18,
    };
    for (at, setting) in Setting::ALL.into_iter().enumerate() {
        assert_eq!(place(setting), at, "{}", setting.as_str());
    }
    assert_eq!(place(Setting::AgentHooks) + 1, Setting::ALL.len());
    let level_place = |level: SettingLevel| match level {
        SettingLevel::AgentChanges => 0,
        SettingLevel::AgentFills => 1,
        SettingLevel::OwnerTypes => 2,
        SettingLevel::RaisesAccess => 3,
    };
    for (at, level) in SettingLevel::ALL.into_iter().enumerate() {
        assert_eq!(level_place(level), at, "{}", level.as_str());
    }
    assert_eq!(
        level_place(SettingLevel::RaisesAccess) + 1,
        SettingLevel::ALL.len()
    );
}

// One allow and one deny for each rule, by its @id.

#[test]
fn owner_locate_tells_the_owner_about_a_deleted_conversation_and_nobody_else() {
    let policy = policy();
    let deleted = conversation("org", "owner", true);
    assert_eq!(
        allowed_by(&person(
            &policy,
            AccessAction::Locate,
            &deleted,
            "org",
            "owner"
        )),
        Some(&["owner.locate".to_owned()][..])
    );
    assert_eq!(
        person(&policy, AccessAction::Locate, &deleted, "org", "other"),
        AccessDecision::Deny(AccessDenial::NotPermitted)
    );
}

#[test]
fn sandbox_reset_admits_an_owner_of_a_live_conversation_in_its_organization_only() {
    let policy = policy();
    let live = conversation("org", "owner", false);
    assert_eq!(
        allowed_by(&person(
            &policy,
            AccessAction::SandboxReset,
            &live,
            "org",
            "owner"
        )),
        Some(&["sandbox.reset".to_owned()][..])
    );
    for (conversation, org, who) in [
        (&live, "org", "other"),
        (&live, "elsewhere", "owner"),
        (&conversation("org", "owner", true), "org", "owner"),
    ] {
        assert_eq!(
            person(&policy, AccessAction::SandboxReset, conversation, org, who),
            AccessDecision::Deny(AccessDenial::NotPermitted)
        );
    }
}

#[test]
fn spec_chatmove_010_only_the_person_who_owns_a_live_chat_moves_it() {
    let policy = policy();
    let live = conversation("org", "owner", false);
    assert_eq!(
        allowed_by(&person(&policy, AccessAction::Move, &live, "org", "owner")),
        Some(&["owner.move".to_owned()][..])
    );
    let of_an_app = conversation("org", "owner", false).in_project_made_for(Some(principal("app")));
    for (chat, org, who) in [
        (&live, "org", "other"),
        (&live, "elsewhere", "owner"),
        (&conversation("org", "owner", true), "org", "owner"),
        (&of_an_app, "org", "owner"),
        (&of_an_app, "org", "app"),
    ] {
        assert_eq!(
            person(&policy, AccessAction::Move, chat, org, who),
            AccessDecision::Deny(AccessDenial::NotPermitted)
        );
    }
}

#[test]
fn owner_act_admits_the_owner_until_the_conversation_is_deleted() {
    let policy = policy();
    assert_eq!(
        allowed_by(&person(
            &policy,
            AccessAction::Act,
            &conversation("org", "owner", false),
            "org",
            "owner"
        )),
        Some(&["owner.act".to_owned()][..])
    );
    assert!(!allowed(&person(
        &policy,
        AccessAction::Act,
        &conversation("org", "owner", true),
        "org",
        "owner"
    )));
}

#[test]
fn owner_terminal_run_admits_the_owner_until_the_conversation_is_deleted() {
    let policy = policy();
    assert_eq!(
        allowed_by(&person(
            &policy,
            AccessAction::TerminalUse,
            &conversation("org", "owner", false),
            "org",
            "owner"
        )),
        Some(&["owner.terminal_run".to_owned()][..])
    );
    for (conversation, org, who) in [
        (conversation("org", "owner", true), "org", "owner"),
        (conversation("org", "owner", false), "org", "someone"),
        (conversation("org", "owner", false), "other", "owner"),
    ] {
        assert!(!allowed(&person(
            &policy,
            AccessAction::TerminalUse,
            &conversation,
            org,
            who
        )));
    }
}

#[test]
fn owner_erase_admits_only_the_owner_of_a_tombstone() {
    let policy = policy();
    let deleted = conversation("org", "owner", true);
    let live = conversation("org", "owner", false);
    assert_eq!(
        allowed_by(&person(
            &policy,
            AccessAction::Erase,
            &deleted,
            "org",
            "owner"
        )),
        Some(&["owner.erase".to_owned()][..])
    );
    assert!(!allowed(&person(
        &policy,
        AccessAction::Erase,
        &live,
        "org",
        "owner"
    )));
    assert_eq!(
        person(&policy, AccessAction::Erase, &deleted, "org", "other"),
        AccessDecision::Deny(AccessDenial::NotPermitted)
    );
}

#[test]
fn owner_read_and_artifact_read_admit_the_owner_until_deleted() {
    let policy = policy();
    for (action, id) in [
        (AccessAction::Read, "owner.read"),
        (AccessAction::ArtifactRead, "owner.artifact_read"),
    ] {
        assert_eq!(
            allowed_by(&person(
                &policy,
                action,
                &conversation("org", "owner", false),
                "org",
                "owner"
            )),
            Some(&[id.to_owned()][..])
        );
        assert!(!allowed(&person(
            &policy,
            action,
            &conversation("org", "owner", true),
            "org",
            "owner"
        )));
        assert!(!allowed(&person(
            &policy,
            action,
            &conversation("org", "owner", false),
            "elsewhere",
            "owner"
        )));
    }
}

#[test]
fn owner_and_device_lists_ask_their_own_catalogue_policies() {
    let policy = policy();
    let (org, owner, other) = (organization("org"), principal("owner"), principal("other"));
    let catalogue = AccessResource::Catalogue {
        owner: &nessa_auth::domain::Owner::person(org.clone(), owner.clone()),
        app_namespace: &nessa_auth::domain::AppNamespace::DEFAULT,
    };
    let list = |principal: &PrincipalId| {
        policy.evaluate(&AccessAsk {
            subject: AccessSubject::Person {
                organization: &org,
                principal,
                app_namespace: &nessa_auth::domain::AppNamespace::DEFAULT,
            },
            action: AccessAction::List,
            resource: catalogue,
            held: None,
            request: RequestShape::default(),
            target: None,
        })
    };
    assert_eq!(
        allowed_by(&list(&owner)),
        Some(&["owner.list".to_owned()][..])
    );
    assert!(!allowed(&list(&other)));
    assert_eq!(
        allowed_by(&paired(
            &policy,
            AccessAction::List,
            catalogue,
            &Paired::default()
        )),
        Some(&["grant.list".to_owned()][..])
    );
}

#[test]
fn owner_workspace_read_is_the_owners_own_windows_and_nobody_elses() {
    let policy = policy();
    let (org, elsewhere, owner, other) = (
        organization("org"),
        organization("elsewhere"),
        principal("owner"),
        principal("other"),
    );
    let read = |organization: &OrganizationId, principal: &PrincipalId| {
        policy.evaluate(&AccessAsk {
            subject: AccessSubject::Person {
                organization,
                principal,
                app_namespace: &nessa_auth::domain::AppNamespace::DEFAULT,
            },
            action: AccessAction::WorkspaceRead,
            resource: AccessResource::Workspace {
                organization: &org,
                owner: &owner,
            },
            held: None,
            request: RequestShape::default(),
            target: None,
        })
    };
    assert_eq!(
        allowed_by(&read(&org, &owner)),
        Some(&["owner.workspace_read".to_owned()][..])
    );
    assert!(!allowed(&read(&org, &other)));
    assert!(!allowed(&read(&elsewhere, &owner)));
    // A paired device signs in as its owner and still reads no window: only
    // a person's own turn does.
    assert!(!allowed(&paired(
        &policy,
        AccessAction::WorkspaceRead,
        AccessResource::Workspace {
            organization: &org,
            owner: &owner,
        },
        &Paired::default()
    )));
}

#[test]
fn owner_workspace_control_is_the_owners_own_windows_and_nobody_elses() {
    let policy = policy();
    let (org, elsewhere, owner, other) = (
        organization("org"),
        organization("elsewhere"),
        principal("owner"),
        principal("other"),
    );
    let control = |organization: &OrganizationId, principal: &PrincipalId| {
        policy.evaluate(&AccessAsk {
            subject: AccessSubject::Person {
                organization,
                principal,
                app_namespace: &nessa_auth::domain::AppNamespace::DEFAULT,
            },
            action: AccessAction::WorkspaceControl,
            resource: AccessResource::Workspace {
                organization: &org,
                owner: &owner,
            },
            held: None,
            request: RequestShape::default(),
            target: None,
        })
    };
    assert_eq!(
        allowed_by(&control(&org, &owner)),
        Some(&["owner.workspace_control".to_owned()][..])
    );
    assert!(!allowed(&control(&org, &other)));
    assert!(!allowed(&control(&elsewhere, &owner)));
    // A paired device signs in as its owner and still moves no window.
    assert!(!allowed(&paired(
        &policy,
        AccessAction::WorkspaceControl,
        AccessResource::Workspace {
            organization: &org,
            owner: &owner,
        },
        &Paired::default()
    )));
}

#[test]
fn owner_channels_are_the_owners_own_and_nobody_elses() {
    let policy = policy();
    let (org, elsewhere, owner, other) = (
        organization("org"),
        organization("elsewhere"),
        principal("owner"),
        principal("other"),
    );
    let cases = [
        (
            AccessAction::ChannelCreate,
            AccessResource::Catalogue {
                owner: &nessa_auth::domain::Owner::person(org.clone(), owner.clone()),
                app_namespace: &nessa_auth::domain::AppNamespace::DEFAULT,
            },
            "owner.channel_create",
        ),
        (
            AccessAction::ChannelList,
            AccessResource::Catalogue {
                owner: &nessa_auth::domain::Owner::person(org.clone(), owner.clone()),
                app_namespace: &nessa_auth::domain::AppNamespace::DEFAULT,
            },
            "owner.channel_list",
        ),
        (
            AccessAction::ChannelUse,
            AccessResource::Channel {
                id: None,
                owner: &nessa_auth::domain::Owner::person(org.clone(), owner.clone()),
                made_for: None,
            },
            "owner.channel_use",
        ),
        (
            AccessAction::ChannelRead,
            AccessResource::Channel {
                id: None,
                owner: &nessa_auth::domain::Owner::person(org.clone(), owner.clone()),
                made_for: None,
            },
            "owner.channel_use",
        ),
        (
            AccessAction::ChannelSettings,
            AccessResource::Channel {
                id: None,
                owner: &nessa_auth::domain::Owner::person(org.clone(), owner.clone()),
                made_for: None,
            },
            "owner.channel_settings",
        ),
    ];
    for (action, resource, id) in cases {
        let ask = |organization: &OrganizationId, principal: &PrincipalId| {
            policy.evaluate(&AccessAsk {
                subject: AccessSubject::Person {
                    organization,
                    principal,
                    app_namespace: &nessa_auth::domain::AppNamespace::DEFAULT,
                },
                action,
                resource,
                held: None,
                request: RequestShape::default(),
                target: None,
            })
        };
        assert_eq!(
            allowed_by(&ask(&org, &owner)),
            Some(&[id.to_owned()][..]),
            "{id}"
        );
        assert!(!allowed(&ask(&org, &other)), "{id}");
        assert!(!allowed(&ask(&elsewhere, &owner)), "{id}");
        // A paired device makes, lists, and uses no channel: a channel can
        // name a folder on this machine.
        assert!(
            !allowed(&paired(&policy, action, resource, &Paired::default())),
            "{id}"
        );
    }
}

#[test]
fn spec_plugin_009_an_app_uses_only_the_project_made_for_it() {
    let policy = policy();
    let (org, elsewhere, owner, app, other_app) = (
        organization("org"),
        organization("elsewhere"),
        principal("owner"),
        principal("app-notes"),
        principal("app-other"),
    );
    let owned = nessa_auth::domain::Owner::person(org.clone(), owner.clone());
    let ask = |organization: &OrganizationId, principal: &PrincipalId, made_for| {
        policy.evaluate(&AccessAsk {
            subject: AccessSubject::Person {
                organization,
                principal,
                app_namespace: &nessa_auth::domain::AppNamespace::DEFAULT,
            },
            action: AccessAction::ChannelUse,
            resource: AccessResource::Channel {
                id: None,
                owner: &owned,
                made_for,
            },
            held: None,
            request: RequestShape::default(),
            target: None,
        })
    };
    assert_eq!(
        allowed_by(&ask(&org, &app, Some(&app))),
        Some(&["app.channel_use".to_owned()][..])
    );
    assert!(!allowed(&ask(&org, &other_app, Some(&app))));
    assert!(!allowed(&ask(&elsewhere, &app, Some(&app))));
    assert!(!allowed(&ask(&org, &app, None)));
    assert!(allowed(&ask(&org, &owner, Some(&app))));
}

#[test]
fn spec_plugin_016_an_app_acts_on_chats_in_the_project_made_for_it() {
    let policy = policy();
    let (org, elsewhere, app, other_app) = (
        organization("org"),
        organization("elsewhere"),
        principal("app-notes"),
        principal("app-other"),
    );
    let live = conversation("org", "owner", false).in_project_made_for(Some(app.clone()));
    let gone = conversation("org", "owner", true).in_project_made_for(Some(app.clone()));
    let plain = conversation("org", "owner", false);
    let ask =
        |action, chat: &Conversation, organization: &OrganizationId, principal: &PrincipalId| {
            policy.evaluate(&AccessAsk {
                subject: AccessSubject::Person {
                    organization,
                    principal,
                    app_namespace: &nessa_auth::domain::AppNamespace::DEFAULT,
                },
                action,
                resource: AccessResource::of(chat),
                held: None,
                request: RequestShape::default(),
                target: None,
            })
        };
    for (action, id) in [
        (AccessAction::Act, "app.made_for_act"),
        (AccessAction::Read, "app.made_for_read"),
        (AccessAction::Locate, "app.made_for_locate"),
        (AccessAction::ChooseRuntime, "app.made_for_choose_runtime"),
    ] {
        assert_eq!(
            allowed_by(&ask(action, &live, &org, &app)),
            Some(&[id.to_owned()][..])
        );
        assert!(!allowed(&ask(action, &live, &org, &other_app)));
        assert!(!allowed(&ask(action, &live, &elsewhere, &app)));
        assert!(!allowed(&ask(action, &plain, &org, &app)));
        assert!(allowed(&ask(action, &live, &org, &principal("owner"))));
    }
    assert!(!allowed(&ask(AccessAction::Act, &gone, &org, &app)));
    assert!(!allowed(&ask(AccessAction::Read, &gone, &org, &app)));
    assert!(!allowed(&ask(
        AccessAction::ChooseRuntime,
        &gone,
        &org,
        &app
    )));
    for action in [
        AccessAction::Erase,
        AccessAction::Share,
        AccessAction::OwnerTransfer,
    ] {
        assert!(!allowed(&ask(action, &live, &org, &app)), "{action:?}");
    }
}

#[test]
fn spec_appchats_003_an_agent_in_a_chat_made_for_an_app_leads_threads_there() {
    let policy = policy();
    let (org, elsewhere, app, guest) = (
        organization("org"),
        organization("elsewhere"),
        principal("app-lab"),
        principal("guest"),
    );
    let made =
        |deleted| conversation("org", "owner", deleted).in_project_made_for(Some(app.clone()));
    let needs = std::cell::Cell::new(PluginRight::SessionsChange);
    let ask = |action,
               chat: &Conversation,
               organization: &OrganizationId,
               principal: &PrincipalId,
               owner_initiated,
               asked| {
        policy.evaluate(&AccessAsk {
            subject: AccessSubject::AgentTurn {
                organization,
                principal,
                owner_initiated,
                conversation: "source",
                is_helper: false,
            },
            action,
            resource: if action == AccessAction::CloseCreated {
                AccessResource::created(chat, Some("source"))
            } else {
                AccessResource::of(chat)
            },
            held: None,
            request: RequestShape {
                thread_access: (action == AccessAction::StartThread).then_some(ThreadAccess {
                    asked,
                    current: "auto",
                    elsewhere: false,
                }),
                app_holds: Some(&[PluginRight::SessionsChange]),
                app_needs: Some(needs.get()),
                ..RequestShape::default()
            },
            target: None,
        })
    };
    let auto = "auto";
    for off in PluginRight::ALL
        .into_iter()
        .filter(|right| !PluginRight::SessionsChange.includes(*right))
    {
        needs.set(off);
        assert!(!allowed(&ask(
            AccessAction::AgentTools,
            &made(false),
            &org,
            &app,
            true,
            auto
        )));
    }
    needs.set(PluginRight::SessionsRead);
    assert!(allowed(&ask(
        AccessAction::AgentTools,
        &made(false),
        &org,
        &app,
        true,
        auto
    )));
    needs.set(PluginRight::SessionsChange);
    for (action, rule, only_when_asked) in [
        (AccessAction::AgentTools, "app.agent_tools", true),
        (AccessAction::StartThread, "app.start_thread", true),
        (AccessAction::CloseCreated, "app.close_created", true),
        (AccessAction::ReadTurns, "app.agent_reads_and_plans", false),
        (AccessAction::PlanWrite, "app.agent_reads_and_plans", false),
        (AccessAction::Post, "app.agent_reads_and_plans", false),
    ] {
        assert_eq!(
            allowed_by(&ask(action, &made(false), &org, &app, true, auto)),
            Some(&[rule.to_owned()][..])
        );
        assert_eq!(
            allowed(&ask(action, &made(false), &org, &app, false, auto)),
            !only_when_asked
        );
        for (chat, organization, principal) in [
            (made(false), &org, &guest),
            (made(false), &elsewhere, &app),
            (made(true), &org, &app),
            (conversation("org", "owner", false), &org, &app),
        ] {
            assert!(!allowed(&ask(
                action,
                &chat,
                organization,
                principal,
                true,
                auto
            )));
        }
    }
    assert!(!allowed(&ask(
        AccessAction::StartThread,
        &made(false),
        &org,
        &app,
        true,
        "full"
    )));
    needs.set(PluginRight::ArtifactsChange);
    for action in [
        AccessAction::AskOwner,
        AccessAction::RequestAccess,
        AccessAction::PublishFile,
    ] {
        assert!(!allowed(&ask(action, &made(false), &org, &app, true, auto)));
    }
}

#[test]
fn spec_appchats_006_an_apps_agent_publishes_only_with_the_apps_right_to_change_artifacts() {
    let policy = policy();
    let (org, elsewhere, app, guest) = (
        organization("org"),
        organization("elsewhere"),
        principal("app-lab"),
        principal("guest"),
    );
    let made =
        |deleted| conversation("org", "owner", deleted).in_project_made_for(Some(app.clone()));
    let ask = |chat: &Conversation,
               organization: &OrganizationId,
               principal: &PrincipalId,
               owner_initiated,
               held: PluginRight| {
        policy.evaluate(&AccessAsk {
            subject: AccessSubject::AgentTurn {
                organization,
                principal,
                owner_initiated,
                conversation: "source",
                is_helper: false,
            },
            action: AccessAction::PublishFile,
            resource: AccessResource::of(chat),
            held: None,
            request: RequestShape {
                app_holds: Some(&[held]),
                app_needs: Some(PluginRight::ArtifactsChange),
                ..RequestShape::default()
            },
            target: None,
        })
    };
    for right in PluginRight::ALL {
        for asked in [true, false] {
            assert_eq!(
                allowed(&ask(&made(false), &org, &app, asked, right)),
                right.includes(PluginRight::ArtifactsChange),
                "{right:?}"
            );
        }
    }
    let held = PluginRight::ArtifactsChange;
    assert_eq!(
        allowed_by(&ask(&made(false), &org, &app, false, held)),
        Some(&["app.agent_publishes".to_owned()][..])
    );
    for (chat, organization, principal) in [
        (made(false), &org, &guest),
        (made(false), &elsewhere, &app),
        (made(true), &org, &app),
        (conversation("org", "owner", false), &org, &app),
    ] {
        assert!(!allowed(&ask(&chat, organization, principal, true, held)));
    }
}

#[test]
fn spec_plugrec_006_a_turn_reaches_records_only_in_its_apps_live_chat_while_they_are_on() {
    let policy = policy();
    let (org, elsewhere, owner, app, guest) = (
        organization("org"),
        organization("elsewhere"),
        principal("owner"),
        principal("app-lab"),
        principal("guest"),
    );
    let made =
        |deleted| conversation("org", "owner", deleted).in_project_made_for(Some(app.clone()));
    let on_now = [PluginRight::SessionsRead, PluginRight::RecordsChange];
    for (action, id) in [
        (AccessAction::AppRecordsRead, "agent.app_records_read"),
        (AccessAction::AppRecordsChange, "agent.app_records_change"),
    ] {
        let ask_as = |is_helper,
                      chat: &Conversation,
                      organization: &OrganizationId,
                      principal: &PrincipalId,
                      owner_initiated,
                      app_holds| {
            policy.evaluate(&AccessAsk {
                subject: AccessSubject::AgentTurn {
                    organization,
                    principal,
                    owner_initiated,
                    conversation: "source",
                    is_helper,
                },
                action,
                resource: AccessResource::of(chat),
                held: None,
                request: RequestShape {
                    app_holds,
                    ..RequestShape::default()
                },
                target: None,
            })
        };
        let ask = |chat: &Conversation,
                   organization: &OrganizationId,
                   principal: &PrincipalId,
                   owner_initiated,
                   app_holds| {
            ask_as(
                false,
                chat,
                organization,
                principal,
                owner_initiated,
                app_holds,
            )
        };
        assert!(!allowed(&ask_as(
            true,
            &made(false),
            &org,
            &owner,
            true,
            Some(&on_now)
        )));
        for (principal, owner_initiated) in [(&app, true), (&owner, true), (&owner, false)] {
            assert_eq!(
                allowed_by(&ask(
                    &made(false),
                    &org,
                    principal,
                    owner_initiated,
                    Some(&on_now)
                )),
                Some(&[id.to_owned()][..])
            );
        }
        for (chat, organization, principal, app_holds) in [
            (made(false), &org, &guest, Some(&on_now[..])),
            (made(false), &elsewhere, &owner, Some(&on_now[..])),
            (made(true), &org, &owner, Some(&on_now[..])),
            (made(false), &org, &owner, Some(&on_now[..1])),
            (made(false), &org, &owner, Some(&[][..])),
            (made(false), &org, &owner, None),
            (
                conversation("org", "owner", false),
                &org,
                &owner,
                Some(&on_now[..]),
            ),
        ] {
            assert!(!allowed(&ask(
                &chat,
                organization,
                principal,
                true,
                app_holds
            )));
        }
        assert_eq!(
            allowed(&ask(
                &made(false),
                &org,
                &owner,
                true,
                Some(&[PluginRight::RecordsRead])
            )),
            action == AccessAction::AppRecordsRead
        );
    }
}

#[test]
fn spec_appright_019_a_turn_uses_machines_only_in_its_apps_live_chat_while_it_may_rent() {
    let policy = policy();
    let (org, owner, app, guest) = (
        organization("org"),
        principal("owner"),
        principal("app-lab"),
        principal("guest"),
    );
    let made =
        |deleted| conversation("org", "owner", deleted).in_project_made_for(Some(app.clone()));
    let reads = [PluginRight::ComputeReadEverywhere];
    let rents = [PluginRight::ComputeChangeEverywhere];
    let other = [
        PluginRight::RecordsChange,
        PluginRight::SessionsChangeEverywhere,
    ];
    for action in [AccessAction::AppMachinesRead, AccessAction::AppMachinesUse] {
        let ask = |chat: &Conversation, principal: &PrincipalId, app_holds| {
            allowed(&policy.evaluate(&AccessAsk {
                subject: AccessSubject::AgentTurn {
                    organization: &org,
                    principal,
                    owner_initiated: true,
                    conversation: "source",
                    is_helper: false,
                },
                action,
                resource: AccessResource::of(chat),
                held: None,
                request: RequestShape {
                    app_holds,
                    ..RequestShape::default()
                },
                target: None,
            }))
        };
        assert!(ask(&made(false), &app, Some(&rents[..])));
        assert!(ask(&made(false), &owner, Some(&rents[..])));
        assert_eq!(
            ask(&made(false), &owner, Some(&reads[..])),
            action == AccessAction::AppMachinesRead
        );
        assert!(!ask(&made(false), &guest, Some(&rents[..])));
        assert!(!ask(&made(true), &owner, Some(&rents[..])));
        assert!(!ask(&made(false), &owner, Some(&other[..])));
        assert!(!ask(&made(false), &owner, None));
        assert!(!ask(
            &conversation("org", "owner", false),
            &owner,
            Some(&rents[..])
        ));
    }
}

#[test]
fn spec_workflow_024_an_agent_reaches_workflows_only_for_its_person_and_as_far_as_its_app() {
    let policy = policy();
    let (org, owner, app, guest) = (
        organization("org"),
        principal("owner"),
        principal("app-workflows"),
        principal("guest"),
    );
    let own = |deleted| conversation("org", "owner", deleted);
    let made = |deleted| own(deleted).in_project_made_for(Some(app.clone()));
    let reads = [PluginRight::WorkflowsReadEverywhere];
    let changes = [PluginRight::WorkflowsChangeEverywhere];
    let other = [PluginRight::SessionsChangeEverywhere];
    for action in [AccessAction::WorkflowsRead, AccessAction::WorkflowsChange] {
        let is_read = action == AccessAction::WorkflowsRead;
        let ask = |chat: &Conversation, principal: &PrincipalId, owner_initiated, app_holds| {
            allowed(&policy.evaluate(&AccessAsk {
                subject: AccessSubject::AgentTurn {
                    organization: &org,
                    principal,
                    owner_initiated,
                    conversation: "source",
                    is_helper: false,
                },
                action,
                resource: AccessResource::of(chat),
                held: None,
                request: RequestShape {
                    app_holds,
                    ..RequestShape::default()
                },
                target: None,
            }))
        };
        assert!(ask(&own(false), &owner, true, None));
        assert!(!ask(&own(false), &owner, false, None));
        assert!(!ask(&own(false), &guest, true, None));
        assert!(!ask(&own(true), &owner, true, None));
        assert!(!ask(&own(false), &app, true, Some(&changes[..])));
        for who in [&owner, &app] {
            assert!(ask(&made(false), who, true, Some(&changes[..])));
            assert!(!ask(&made(false), who, false, Some(&changes[..])));
            assert_eq!(ask(&made(false), who, true, Some(&reads[..])), is_read);
            assert!(!ask(&made(false), who, true, Some(&other[..])));
            assert!(!ask(&made(false), who, true, None));
            assert!(!ask(&made(true), who, true, Some(&changes[..])));
        }
        assert!(!ask(&made(false), &guest, true, Some(&changes[..])));
    }
}

#[test]
fn spec_workflow_024_an_agent_reaches_no_workflows_from_a_groups_chat() {
    use nessa_auth::domain::{AppNamespace, GroupId, Owner, OwnerRef};
    let policy = policy().with_groups(std::sync::Arc::new(Closures));
    let (org, member, app) = (
        organization("org"),
        principal("owner"),
        principal("app-workflows"),
    );
    let team = OwnerRef::Group(GroupId::new("team").unwrap());
    let person = OwnerRef::Person(member.clone());
    let changes = [PluginRight::WorkflowsChangeEverywhere];
    let ask = |action, subject: &OwnerRef, made_for| {
        let owner = Owner::new(org.clone(), subject.clone());
        allowed(&policy.evaluate(&AccessAsk {
            subject: AccessSubject::AgentTurn {
                organization: &org,
                principal: &member,
                owner_initiated: true,
                conversation: "source",
                is_helper: false,
            },
            action,
            resource: AccessResource::Conversation {
                id: None,
                owner: &owner,
                app_namespace: &AppNamespace::DEFAULT,
                deleted: false,
                created_by: None,
                project_lead: None,
                asked_of: None,
                agent: None,
                made_for,
                full_access: false,
                decision_helper: false,
            },
            held: None,
            request: RequestShape {
                app_holds: Some(&changes[..]),
                ..RequestShape::default()
            },
            target: None,
        }))
    };
    for action in [AccessAction::WorkflowsRead, AccessAction::WorkflowsChange] {
        for made_for in [None, Some(&app)] {
            assert!(ask(action, &person, made_for));
            assert!(!ask(action, &team, made_for));
        }
    }
}

#[test]
fn spec_workflow_031_a_due_workflow_starts_as_its_maker_may_now() {
    use nessa_auth::domain::{AppNamespace, GroupId, Owner, OwnerRef};
    let ask = |policy: &CedarConversationAccessPolicy, person: &str, owner: OwnerRef, app_holds| {
        let (org, who) = (organization("org"), principal(person));
        policy.evaluate(&AccessAsk {
            subject: AccessSubject::Person {
                organization: &org,
                principal: &who,
                app_namespace: &AppNamespace::DEFAULT,
            },
            action: AccessAction::WorkflowsStartDue,
            resource: AccessResource::Catalogue {
                owner: &Owner::new(org.clone(), owner),
                app_namespace: &AppNamespace::DEFAULT,
            },
            held: None,
            request: RequestShape {
                app_holds,
                ..RequestShape::default()
            },
            target: None,
        })
    };
    let own = |person: &str| OwnerRef::Person(principal(person));
    let members = policy().with_groups(std::sync::Arc::new(Closures));
    let may = |person, owner, holds| allowed(&ask(&members, person, owner, holds));
    assert!(may("owner", own("owner"), None));
    assert!(!may("owner", own("kai"), None));
    let team = OwnerRef::Group(GroupId::new("team").unwrap());
    assert!(!may("owner", team, None));
    assert!(!may("gone", own("gone"), None));
    assert!(!may("unknown", own("unknown"), None));
    let asked = ask(&members, "broken", own("broken"), None);
    assert_eq!(asked, AccessDecision::Deny(AccessDenial::Unavailable));
    assert!(!allowed(&ask(&policy(), "owner", own("owner"), None)));

    let changes = [PluginRight::WorkflowsChangeEverywhere];
    let reads = [PluginRight::WorkflowsReadEverywhere];
    assert!(may("owner", own("owner"), Some(&changes[..])));
    assert!(!may("owner", own("owner"), Some(&reads[..])));
    assert!(!may("owner", own("owner"), Some(&[])));
}

#[test]
fn spec_companion_003_a_view_is_shown_while_its_app_may_change_the_chat() {
    let policy = policy();
    let may_for = |acts_for: Option<&str>,
                   chat: &Conversation,
                   organization_id: &str,
                   who: &str,
                   app_holds| {
        let acts_for = acts_for.map(principal);
        let (org, who) = (organization(organization_id), principal(who));
        let decision = policy.evaluate(&AccessAsk {
            subject: AccessSubject::Person {
                organization: &org,
                principal: &who,
                app_namespace: &nessa_auth::domain::AppNamespace::DEFAULT,
            },
            action: AccessAction::CompanionShow,
            resource: AccessResource::of(chat),
            held: None,
            request: RequestShape {
                app_holds,
                app_acts_for: acts_for.as_ref(),
                ..RequestShape::default()
            },
            target: None,
        });
        assert_ne!(decision, AccessDecision::Deny(AccessDenial::Unavailable));
        allowed(&decision)
    };
    let may = |chat: &Conversation, organization_id: &str, who: &str, app_holds| {
        may_for(Some("owner"), chat, organization_id, who, app_holds)
    };
    let everywhere = [PluginRight::SessionsChangeEverywhere];
    let own = [PluginRight::SessionsChange];
    let reads = [PluginRight::SessionsReadEverywhere];
    let persons = conversation("org", "owner", false);
    assert!(may(&persons, "org", "app", Some(&everywhere[..])));
    for acts_for in [Some("another"), Some("app"), None] {
        assert!(
            !may_for(acts_for, &persons, "org", "app", Some(&everywhere[..])),
            "{acts_for:?}"
        );
    }
    for refused in [Some(&own[..]), Some(&reads[..]), Some(&[][..]), None] {
        assert!(!may(&persons, "org", "app", refused), "{refused:?}");
    }
    assert!(!may(&persons, "other", "app", Some(&everywhere[..])));
    let deleted = conversation("org", "owner", true);
    assert!(!may(&deleted, "org", "app", Some(&everywhere[..])));
    let team = nessa_auth::domain::GroupId::new("team").unwrap();
    let given_to_a_team = Conversation::new(
        persons.id().clone(),
        Creation::new(
            nessa_auth::domain::Owner::new(
                organization("org"),
                nessa_auth::domain::OwnerRef::Group(team),
            ),
            principal("owner"),
            "panel".into(),
            "create".into(),
            1,
        )
        .unwrap(),
        AgentId::CLAUDE,
        ConversationModelId::new("test-model").unwrap(),
        ConversationApprovalMode::Ask,
    );
    assert!(!may(&given_to_a_team, "org", "app", Some(&everywhere[..])));
    let made = persons.in_project_made_for(Some(principal("app")));
    assert!(may(&made, "org", "app", Some(&own[..])));
    assert!(!may(&made, "org", "another", Some(&own[..])));
    assert!(!may(&made, "org", "app", Some(&reads[..])));
}

#[test]
fn spec_companion_001_002_a_plugin_changes_its_own_and_a_person_only_removes() {
    let policy = policy().with_apps(Arc::new(PhonesApp));
    let (phones, other) = (
        ExtensionAppId::new("phones").unwrap(),
        ExtensionAppId::new("other").unwrap(),
    );
    let live = conversation("org", "owner", false);
    let may = |action, chat: &Conversation, org: &str, who: &str, of| {
        let (org, who) = (organization(org), principal(who));
        let mut ask = AccessAsk::person(action, chat, &org, &who);
        ask.request.companion_of = of;
        let decision = policy.evaluate(&ask);
        assert_ne!(decision, AccessDecision::Deny(AccessDenial::Unavailable));
        allowed(&decision)
    };
    let (set, remove) = (AccessAction::CompanionSet, AccessAction::CompanionRemove);
    let (own, others, nessas) = (
        Some(CompanionOf::App(&phones)),
        Some(CompanionOf::App(&other)),
        Some(CompanionOf::Nessa),
    );
    for (who, of, may_set, may_remove) in [
        ("app:owner:phones", own, true, true),
        ("app:owner:phones", others, false, false),
        ("app:owner:phones", nessas, false, false),
        ("app:owner:phones", None, false, false),
        ("app:owner:gone", own, false, false),
        ("owner", own, false, true),
        ("owner", nessas, false, true),
        ("owner", None, false, false),
    ] {
        assert_eq!(may(set, &live, "org", who, of), may_set, "{who} {of:?}");
        assert_eq!(
            may(remove, &live, "org", who, of),
            may_remove,
            "{who} {of:?}"
        );
        let deleted = conversation("org", "owner", true);
        for action in [set, remove] {
            assert!(!may(action, &deleted, "org", who, of));
            assert!(!may(action, &live, "elsewhere", who, of));
        }
    }
}

struct PhonesApp;

impl AppReaches for PhonesApp {
    fn reach(
        &self,
        _: &OrganizationId,
        app: &PrincipalId,
        _: u64,
    ) -> Result<Option<AppReach>, AccessError> {
        Ok((app.as_str() == "app:owner:phones").then(|| AppReach {
            app: ExtensionAppId::new("phones").unwrap(),
            acts_for: principal("owner"),
            rights: AppRights::new(PluginRight::SessionsChange, &[]),
        }))
    }
}

#[test]
fn owner_unshare_and_shares_need_ownership_alone() {
    let policy = policy();
    for (action, id) in [
        (AccessAction::Unshare, "owner.unshare"),
        (AccessAction::Shares, "owner.shares"),
    ] {
        assert_eq!(
            allowed_by(&person(
                &policy,
                action,
                &conversation("org", "owner", true),
                "org",
                "owner"
            )),
            Some(&[id.to_owned()][..])
        );
        assert!(!allowed(&person(
            &policy,
            action,
            &conversation("org", "owner", false),
            "org",
            "other"
        )));
        assert!(!allowed(&paired(
            &policy,
            action,
            on(&conversation("org", "owner", false)),
            &Paired::default()
        )));
    }
}

#[test]
fn owner_share_needs_a_reader_paired_by_the_owner() {
    let policy = policy();
    let live = conversation("org", "owner", false);
    let reads = [grant("sessions.history", gateway())];
    assert_eq!(
        allowed_by(&share(&policy, &live, "owner", "org", "owner", &reads)),
        Some(&["owner.share".to_owned()][..])
    );
    assert!(!allowed(&share(
        &policy,
        &live,
        "owner",
        "org",
        "owner",
        &[grant("environment.serve", gateway())]
    )));
    // No target at all is never a share.
    assert!(!allowed(&person(
        &policy,
        AccessAction::Share,
        &live,
        "org",
        "owner"
    )));
}

#[test]
fn grant_artifact_read_follows_the_read_capability() {
    let policy = policy();
    let peer = Paired {
        signed_in_as: "gateway:peer",
        ..Paired::default()
    };
    let live = conversation("org", "owner", false);
    assert_eq!(
        allowed_by(&paired(
            &policy,
            AccessAction::ArtifactRead,
            on(&live),
            &peer
        )),
        Some(&["grant.artifact_read".to_owned()][..])
    );
    assert!(!allowed(&paired(
        &policy,
        AccessAction::ArtifactRead,
        on(&live),
        &Paired {
            signed_in_as: "gateway:peer",
            held: None,
            ..Paired::default()
        }
    )));
    let deleted = conversation("org", "owner", true);
    assert!(!allowed(&paired(
        &policy,
        AccessAction::ArtifactRead,
        on(&deleted),
        &peer
    )));
}

#[test]
fn grant_read_reads_its_grantors_live_conversation_with_any_role() {
    let policy = policy();
    assert_eq!(
        allowed_by(&paired(
            &policy,
            AccessAction::Read,
            on(&conversation("org", "owner", false)),
            &Paired::default()
        )),
        Some(&["grant.read".to_owned()][..])
    );
    assert!(!allowed(&paired(
        &policy,
        AccessAction::Read,
        on(&conversation("org", "owner", false)),
        &Paired {
            held: None,
            ..Paired::default()
        }
    )));
}

#[test]
fn grant_catalogue_entry_shows_a_granted_tombstone() {
    let policy = policy();
    assert_eq!(
        allowed_by(&paired(
            &policy,
            AccessAction::CatalogueEntry,
            on(&conversation("org", "owner", true)),
            &Paired::default()
        )),
        Some(&["grant.catalogue_entry".to_owned()][..])
    );
    assert!(!allowed(&paired(
        &policy,
        AccessAction::CatalogueEntry,
        on(&conversation("org", "other", false)),
        &Paired::default()
    )));
}

/// A device signed in as the binding owner, holding only read, is denied
/// comment and drive. Removing `capabilities.contains` from those permits
/// would allow them: the other conditions of the permit already hold.
#[test]
fn grant_comment_and_drive_need_their_capability() {
    let policy = policy();
    let live = conversation("org", "owner", false);
    for (action, role, id) in [
        (
            AccessAction::Comment,
            Capabilities::comment(),
            "grant.comment",
        ),
        (AccessAction::Drive, Capabilities::drive(), "grant.drive"),
    ] {
        assert_eq!(
            allowed_by(&paired(
                &policy,
                action,
                on(&live),
                &Paired {
                    held: Some(role),
                    ..Paired::default()
                }
            )),
            Some(&[id.to_owned()][..])
        );
        assert_eq!(
            paired(&policy, action, on(&live), &Paired::default()),
            AccessDecision::Deny(AccessDenial::NotPermitted)
        );
    }
}

/// A peer holding drive comments and drives. Holding only read, it does
/// neither. Removing `capabilities.contains` from the permit would let the
/// read-only peer through: the other conditions already hold.
#[test]
fn a_peer_comments_and_drives_when_the_grant_names_the_capability() {
    let policy = policy();
    let live = conversation("org", "owner", false);
    let peer = |held| Paired {
        signed_in_as: "gateway:peer",
        held,
        ..Paired::default()
    };
    for (action, id) in [
        (AccessAction::Comment, "grant.comment"),
        (AccessAction::Drive, "grant.drive"),
    ] {
        assert_eq!(
            allowed_by(&paired(
                &policy,
                action,
                on(&live),
                &peer(Some(Capabilities::drive()))
            )),
            Some(&[id.to_owned()][..])
        );
    }
    assert_eq!(
        paired(
            &policy,
            AccessAction::Drive,
            on(&live),
            &peer(Some(Capabilities::read()))
        ),
        AccessDecision::Deny(AccessDenial::NotPermitted)
    );
    assert!(allowed(&paired(
        &policy,
        AccessAction::Read,
        on(&live),
        &peer(Some(Capabilities::read()))
    )));
}

#[test]
fn drive_text_only_refuses_what_a_driver_could_name_unshared() {
    let policy = policy();
    let live = conversation("org", "owner", false);
    let driver = Paired {
        held: Some(Capabilities::drive()),
        ..Paired::default()
    };
    assert!(allowed(&paired(
        &policy,
        AccessAction::Drive,
        on(&live),
        &driver
    )));
    assert_eq!(
        paired(
            &policy,
            AccessAction::Drive,
            on(&live),
            &Paired {
                request: RequestShape {
                    files: true,
                    ..RequestShape::default()
                },
                ..driver
            }
        ),
        AccessDecision::Deny(AccessDenial::Forbidden {
            policies: vec!["drive.text_only".into()]
        })
    );
}

#[test]
fn grant_note_deliver_needs_comment_or_drive_on_a_live_conversation() {
    let policy = policy();
    let deliver = |held: Option<Capabilities>, deleted: bool| {
        policy.evaluate(&AccessAsk {
            subject: AccessSubject::GrantHolder {
                receiver: "receiver-1",
            },
            action: AccessAction::NoteDeliver,
            resource: on(&conversation("org", "owner", deleted)),
            held,
            request: RequestShape::default(),
            target: None,
        })
    };
    assert_eq!(
        allowed_by(&deliver(Some(Capabilities::comment()), false)),
        Some(&["grant.note_deliver".to_owned()][..])
    );
    assert!(!allowed(&deliver(Some(Capabilities::read()), false)));
    assert!(!allowed(&deliver(Some(Capabilities::drive()), true)));
    assert!(!allowed(&deliver(None, false)));
}

#[test]
fn a_paired_reader_writes_nothing_else() {
    let policy = policy();
    let (org, owner) = (organization("org"), principal("owner"));
    assert_eq!(
        paired(
            &policy,
            AccessAction::Write,
            AccessResource::Catalogue {
                owner: &nessa_auth::domain::Owner::person(org.clone(), owner.clone()),
                app_namespace: &nessa_auth::domain::AppNamespace::DEFAULT,
            },
            &Paired {
                held: Some(Capabilities::drive()),
                ..Paired::default()
            }
        ),
        AccessDecision::Deny(AccessDenial::NotPermitted)
    );
}

// The bundle as built.

/// A bundle that does not parse, does not validate strictly, holds a
/// policy without an `@id`, or repeats an `@id` is refused when it is built.
#[test]
fn a_malformed_bundle_fails_construction() {
    let policies = POLICIES.join("\n");
    assert!(CedarConversationAccessPolicy::from_sources("{", &policies).is_err());
    assert!(CedarConversationAccessPolicy::from_sources(SCHEMA, "permit (").is_err());
    let unknown_attribute = r#"@id("x") permit (principal is NessaConversation::Person, action == NessaConversation::Action::"conversation.act", resource) when { principal.nope };"#;
    let strict = CedarConversationAccessPolicy::from_sources(SCHEMA, unknown_attribute);
    assert!(strict.is_err_and(|error| error.contains("do not validate")));
    let unnamed = r#"permit (principal is NessaConversation::Person, action == NessaConversation::Action::"conversation.act", resource is NessaConversation::Conversation);"#;
    let missing = CedarConversationAccessPolicy::from_sources(SCHEMA, unnamed);
    assert!(missing.is_err_and(|error| error.contains("no @id")));
    let blank = r#"@id("") permit (principal is NessaConversation::Person, action == NessaConversation::Action::"conversation.act", resource is NessaConversation::Conversation);"#;
    assert!(CedarConversationAccessPolicy::from_sources(SCHEMA, blank).is_err());
    let twice = r#"
        @id("owner.act") permit (principal is NessaConversation::Person, action == NessaConversation::Action::"conversation.act", resource is NessaConversation::Conversation);
        @id("owner.act") forbid (principal is NessaConversation::Person, action == NessaConversation::Action::"conversation.act", resource is NessaConversation::Conversation);
    "#;
    let duplicate = CedarConversationAccessPolicy::from_sources(SCHEMA, twice);
    assert!(duplicate.is_err_and(|error| error.contains("not unique")));
}

/// Entities the schema does not accept are refused as unavailable, never
/// taken for a policy's no.
#[test]
fn an_entity_the_schema_refuses_fails_closed() {
    // A schema whose `Person.organization` is a number: every person the
    // adapter builds is refused by it, while the policy still validates.
    let mut schema: serde_json::Value = serde_json::from_str(SCHEMA).unwrap();
    schema["NessaConversation"]["entityTypes"]["Person"]["shape"]["attributes"]["organization"]
        ["type"] = "Long".into();
    let schema = schema.to_string();
    let bundle = r#"@id("allow") permit (principal is NessaConversation::Person, action == NessaConversation::Action::"conversation.act", resource is NessaConversation::Conversation);"#;
    let policy = CedarConversationAccessPolicy::from_sources(&schema, bundle).expect("validates");
    assert_eq!(
        person(
            &policy,
            AccessAction::Act,
            &conversation("org", "owner", false),
            "org",
            "owner"
        ),
        AccessDecision::Deny(AccessDenial::Unavailable)
    );
}

/// A rule that errors while it is evaluated refuses as unavailable, even
/// where Cedar would skip it and allow.
#[test]
fn an_evaluation_error_fails_closed() {
    let bundle = r#"
        @id("allow")
        permit (principal is NessaConversation::Person, action == NessaConversation::Action::"conversation.act", resource is NessaConversation::Conversation);
        @id("overflows")
        forbid (principal, action, resource)
        when { 9223372036854775807 + 1 > 0 };
    "#;
    let policy = CedarConversationAccessPolicy::from_sources(SCHEMA, bundle).expect("validates");
    assert_eq!(
        person(
            &policy,
            AccessAction::Act,
            &conversation("org", "owner", false),
            "org",
            "owner"
        ),
        AccessDecision::Deny(AccessDenial::Unavailable)
    );
}

// Truth tables: each answer written out, as the Rust each rule replaced
// gave it.

const PEOPLE: [(&str, &str); 3] = [("org", "owner"), ("org", "other"), ("elsewhere", "owner")];
const ROLES: [Option<Capabilities>; 4] = [
    None,
    Some(Capabilities::read()),
    Some(Capabilities::comment()),
    Some(Capabilities::drive()),
];

/// `OwnerAccess::admit_to` (act, then locate on a refusal) for every caller
/// and deletion: the owner acts on a live conversation and is told a
/// deleted one was deleted; anybody else is told it does not exist.
#[test]
fn owner_access_tells_only_the_owner_of_a_deletion() {
    use ConversationRefusal::{Deleted, NotFound};
    let policy = policy();
    let access = OwnerAccess::new(&policy);
    type Row<'a> = (
        (&'a str, &'a str),
        bool,
        Result<(), ConversationRefusal>,
        bool,
    );
    let table: [Row<'_>; 6] = [
        // (caller, deleted, act, locates)
        (("org", "owner"), false, Ok(()), true),
        (("org", "owner"), true, Err(Deleted), true),
        (("org", "other"), false, Err(NotFound), false),
        (("org", "other"), true, Err(NotFound), false),
        (("elsewhere", "owner"), false, Err(NotFound), false),
        (("elsewhere", "owner"), true, Err(NotFound), false),
    ];
    for ((org, who), deleted, act, locates) in table {
        let record = conversation("org", "owner", deleted);
        let (org, who) = (organization(org), principal(who));
        assert_eq!(
            access.admit_to(AccessAction::Act, &record, &org, &who),
            act,
            "{org:?} {who:?} deleted={deleted}"
        );
        assert_eq!(access.locates(&record, &org, &who), Ok(locates));
    }
}

/// An evaluator that cannot decide makes every owner admission unavailable.
#[test]
fn owner_access_the_policy_cannot_decide_is_unavailable() {
    struct Undecided;
    impl ConversationAccessPolicyEvaluator for Undecided {
        fn evaluate(&self, _: &AccessAsk<'_>) -> AccessDecision {
            AccessDecision::Deny(AccessDenial::Unavailable)
        }
    }
    let record = conversation("org", "owner", false);
    let access = OwnerAccess::new(&Undecided);
    let (org, owner) = (organization("org"), principal("owner"));
    assert_eq!(
        access.admit_to(AccessAction::Act, &record, &org, &owner),
        Err(ConversationRefusal::Unavailable)
    );
    assert_eq!(
        access.locates(&record, &org, &owner),
        Err(ConversationRefusal::Unavailable)
    );
}

/// What a paired reader may do, for every binding, signer, deletion and
/// role: it reads its grantor's live conversation with any role; comments
/// with Comment or Drive and drives with Drive, a device and a peer gateway
/// alike; sees a granted tombstone in its catalogue; and never writes,
/// shares or takes owner write commands. A device lists its grant scope.
#[test]
fn paired_access_answers_its_truth_table() {
    let policy = policy();
    for deleted in [false, true] {
        let record = conversation("org", "owner", deleted);
        for (org, binding_owner) in PEOPLE {
            for signed_in_as in [binding_owner, "gateway:peer"] {
                for held in ROLES {
                    let facts = Paired {
                        org,
                        signed_in_as,
                        binding_owner,
                        held,
                        request: RequestShape::default(),
                    };
                    let (borg, bowner) = (organization(org), principal(binding_owner));
                    // The binding's owner's conversation, in its
                    // organization.
                    let grantors = (org, binding_owner) == ("org", "owner");
                    let owned = grantors && !deleted;
                    assert_eq!(
                        allowed(&paired(&policy, AccessAction::Read, on(&record), &facts)),
                        owned && held.is_some(),
                        "read {org} {binding_owner} {signed_in_as} {held:?} deleted={deleted}"
                    );
                    // Comment and drive follow the capability, for a device
                    // and for a peer. Removing `capabilities.contains` from
                    // the permit would allow a read-only grant.
                    for (action, roles) in [
                        (
                            AccessAction::Comment,
                            &[Capabilities::comment(), Capabilities::drive()][..],
                        ),
                        (AccessAction::Drive, &[Capabilities::drive()][..]),
                    ] {
                        assert_eq!(
                            allowed(&paired(&policy, action, on(&record), &facts)),
                            owned && held.is_some_and(|held| roles.contains(&held)),
                            "{} {org} {binding_owner} {signed_in_as} {held:?} deleted={deleted}",
                            action.name()
                        );
                    }
                    // The catalogue's grant predicate: granted, and the
                    // binding owner's rows, tombstones included.
                    assert_eq!(
                        allowed(&paired(
                            &policy,
                            AccessAction::CatalogueEntry,
                            on(&record),
                            &facts
                        )),
                        grantors && held.is_some(),
                    );
                    // The share commands refuse a paired device by what it is.
                    for action in [
                        AccessAction::Share,
                        AccessAction::Unshare,
                        AccessAction::Shares,
                    ] {
                        assert!(!allowed(&paired(&policy, action, on(&record), &facts)));
                    }
                    // No owner command no grant role names is ever a paired
                    // reader's.
                    let catalogue = AccessResource::Catalogue {
                        owner: &nessa_auth::domain::Owner::person(borg.clone(), bowner.clone()),
                        app_namespace: &nessa_auth::domain::AppNamespace::DEFAULT,
                    };
                    assert!(!allowed(&paired(
                        &policy,
                        AccessAction::Write,
                        catalogue,
                        &facts
                    )));
                }
            }
        }
    }
}

/// A driver sends text, as its truth table: a Drive command naming
/// attachments or files, or a receipt lookup for `create`, is refused, and
/// anything else is let through (row J14).
#[test]
fn drive_text_only_answers_its_truth_table() {
    fn drives_only_text(attachments: bool, files: bool, receipt: Option<&str>) -> bool {
        !(attachments || files || receipt == Some("create"))
    }
    let policy = policy();
    let live = conversation("org", "owner", false);
    for attachments in [false, true] {
        for files in [false, true] {
            for receipt_operation in [None, Some("create"), Some("send"), Some("stop")] {
                let decision = paired(
                    &policy,
                    AccessAction::Drive,
                    on(&live),
                    &Paired {
                        held: Some(Capabilities::drive()),
                        request: RequestShape {
                            attachments,
                            files,
                            receipt_operation,
                            grantee: None,
                            ..Default::default()
                        },
                        ..Paired::default()
                    },
                );
                assert_eq!(
                    allowed(&decision),
                    drives_only_text(attachments, files, receipt_operation),
                    "{attachments} {files} {receipt_operation:?}"
                );
                // A note carries no attachments rule: Comment ignores them.
                let comment = paired(
                    &policy,
                    AccessAction::Comment,
                    on(&live),
                    &Paired {
                        held: Some(Capabilities::comment()),
                        request: RequestShape {
                            attachments,
                            files,
                            receipt_operation,
                            grantee: None,
                            ..Default::default()
                        },
                        ..Paired::default()
                    },
                );
                assert!(allowed(&comment));
            }
        }
    }
}

#[test]
fn owner_share_answers_its_truth_table() {
    let policy = policy();
    let elsewhere = Resource::new(
        organization("elsewhere"),
        ResourceId::new("gateway").unwrap(),
    );
    let other = Resource::new(organization("org"), ResourceId::new("other").unwrap());
    let grant_sets: [Vec<Grant>; 6] = [
        vec![],
        vec![grant("sessions.history", gateway())],
        vec![grant("sessions.history", other.clone())],
        vec![grant("sessions.history", elsewhere.clone())],
        vec![grant("environment.serve", gateway())],
        vec![
            grant("environment.serve", gateway()),
            grant("sessions.history", gateway()),
        ],
    ];
    for deleted in [false, true] {
        let record = conversation("org", "owner", deleted);
        for who in ["owner", "other"] {
            for (target_org, target_owner) in PEOPLE {
                for grants in &grant_sets {
                    let expected = who == "owner"
                        && !deleted
                        && organization(target_org) == organization("org")
                        && principal(target_owner) == principal(who)
                        && grants.iter().any(|grant| {
                            grant.action().as_str() == "sessions.history"
                                && grant.resource() == &gateway()
                        });
                    assert_eq!(
                        allowed(&share(
                            &policy,
                            &record,
                            who,
                            target_org,
                            target_owner,
                            grants
                        )),
                        expected,
                        "{who} {target_org} {target_owner} {grants:?} deleted={deleted}"
                    );
                }
            }
        }
    }
}

/// What a paired party is told, for every signer, role held, deletion and
/// request: allowed; a party that may read the conversation, a peer gateway
/// included, forbidden what its capability or request does not allow; a
/// granted tombstone told it was deleted when the party signed in as its
/// owner, as the socket's owner check told it; and anything else told it
/// does not exist, as an ungranted id is (rows G1, J11 to J14). A peer
/// without a grant, or with one on a deleted conversation, learns no more
/// than from a missing id.
#[test]
fn paired_access_tells_each_refusal_as_its_table_says() {
    use PairedRefusal::{Deleted, Forbidden, NotFound};
    let policy = policy();
    let (org, owner, peer) = (
        organization("org"),
        principal("owner"),
        principal("gateway:peer"),
    );
    let attachments = RequestShape {
        attachments: true,
        ..RequestShape::default()
    };
    let text = RequestShape::default();
    type Row<'a> = (
        bool,
        AccessAction,
        Option<Capabilities>,
        bool,
        RequestShape<'a>,
        Result<(), PairedRefusal>,
    );
    // (peer, action, held, deleted, request, told)
    let table: [Row<'_>; 32] = [
        (false, AccessAction::Read, None, false, text, Err(NotFound)),
        (
            false,
            AccessAction::Read,
            Some(Capabilities::read()),
            false,
            text,
            Ok(()),
        ),
        (
            false,
            AccessAction::Read,
            Some(Capabilities::drive()),
            false,
            text,
            Ok(()),
        ),
        (false, AccessAction::Read, None, true, text, Err(NotFound)),
        (
            false,
            AccessAction::Read,
            Some(Capabilities::read()),
            true,
            text,
            Err(Deleted),
        ),
        (
            false,
            AccessAction::Comment,
            None,
            false,
            text,
            Err(NotFound),
        ),
        (
            false,
            AccessAction::Comment,
            Some(Capabilities::read()),
            false,
            text,
            Err(Forbidden),
        ),
        (
            false,
            AccessAction::Comment,
            Some(Capabilities::comment()),
            false,
            text,
            Ok(()),
        ),
        (
            false,
            AccessAction::Comment,
            Some(Capabilities::drive()),
            false,
            text,
            Ok(()),
        ),
        (
            false,
            AccessAction::Comment,
            Some(Capabilities::comment()),
            false,
            attachments,
            Ok(()),
        ),
        (
            false,
            AccessAction::Comment,
            Some(Capabilities::comment()),
            true,
            text,
            Err(Deleted),
        ),
        (
            false,
            AccessAction::Comment,
            None,
            true,
            text,
            Err(NotFound),
        ),
        (false, AccessAction::Drive, None, false, text, Err(NotFound)),
        (
            false,
            AccessAction::Drive,
            Some(Capabilities::read()),
            false,
            text,
            Err(Forbidden),
        ),
        (
            false,
            AccessAction::Drive,
            Some(Capabilities::comment()),
            false,
            text,
            Err(Forbidden),
        ),
        (
            false,
            AccessAction::Drive,
            Some(Capabilities::drive()),
            false,
            text,
            Ok(()),
        ),
        (
            false,
            AccessAction::Drive,
            Some(Capabilities::drive()),
            false,
            attachments,
            Err(Forbidden),
        ),
        (
            false,
            AccessAction::Drive,
            None,
            false,
            attachments,
            Err(NotFound),
        ),
        (
            false,
            AccessAction::Drive,
            Some(Capabilities::drive()),
            true,
            text,
            Err(Deleted),
        ),
        // A role below the action's on a deleted conversation is told it
        // was deleted: the policy says nothing of a role on a tombstone.
        (
            false,
            AccessAction::Drive,
            Some(Capabilities::read()),
            true,
            text,
            Err(Deleted),
        ),
        (false, AccessAction::Drive, None, true, text, Err(NotFound)),
        (
            true,
            AccessAction::Read,
            Some(Capabilities::read()),
            false,
            text,
            Ok(()),
        ),
        (true, AccessAction::Read, None, false, text, Err(NotFound)),
        // A peer's own principal owns nothing, so it is never told of a
        // deletion.
        (
            true,
            AccessAction::Read,
            Some(Capabilities::read()),
            true,
            text,
            Err(NotFound),
        ),
        (
            true,
            AccessAction::Comment,
            Some(Capabilities::comment()),
            false,
            text,
            Ok(()),
        ),
        (
            true,
            AccessAction::Comment,
            None,
            false,
            text,
            Err(NotFound),
        ),
        (
            true,
            AccessAction::Drive,
            Some(Capabilities::drive()),
            false,
            text,
            Ok(()),
        ),
        (true, AccessAction::Drive, None, true, text, Err(NotFound)),
        (
            true,
            AccessAction::Drive,
            Some(Capabilities::drive()),
            true,
            text,
            Err(NotFound),
        ),
        (
            true,
            AccessAction::Drive,
            Some(Capabilities::drive()),
            false,
            attachments,
            Err(Forbidden),
        ),
        (true, AccessAction::Comment, None, true, text, Err(NotFound)),
        (
            true,
            AccessAction::Comment,
            Some(Capabilities::comment()),
            true,
            text,
            Err(NotFound),
        ),
    ];
    for (is_peer, action, held, deleted, request, told) in table {
        let record = conversation("org", "owner", deleted);
        let access = PairedAccess::new(
            &policy,
            PairedParty {
                organization: &org,
                signed_in_as: if is_peer { &peer } else { &owner },
                binding_owner: &owner,
                receiver: "receiver-1",
            },
        );
        assert_eq!(
            access.admit(action, &record, held, request),
            told,
            "peer={is_peer} {} {held:?} deleted={deleted} {request:?}",
            action.name()
        );
    }
}

/// A paired party lists its granted scope, sends no other owner
/// command and shares nothing, and an
/// evaluator that cannot decide makes every paired question unavailable.
#[test]
fn paired_access_lists_its_scope_but_shares_nothing_and_fails_closed() {
    struct Undecided;
    impl ConversationAccessPolicyEvaluator for Undecided {
        fn evaluate(&self, _: &AccessAsk<'_>) -> AccessDecision {
            AccessDecision::Deny(AccessDenial::Unavailable)
        }
    }
    let policy = policy();
    let (org, owner) = (organization("org"), principal("owner"));
    let party = PairedParty {
        organization: &org,
        signed_in_as: &owner,
        binding_owner: &owner,
        receiver: "receiver-1",
    };
    let record = conversation("org", "owner", false);
    let access = PairedAccess::new(&policy, party);
    assert_eq!(access.admit_catalogue(AccessAction::List), Ok(()));
    assert_eq!(
        access.admit_catalogue(AccessAction::Write),
        Err(PairedRefusal::Forbidden)
    );
    for action in [
        AccessAction::Share,
        AccessAction::Unshare,
        AccessAction::Shares,
    ] {
        assert_eq!(
            access.allows(action, &record, Some(Capabilities::drive())),
            Ok(false)
        );
    }
    let undecided = PairedAccess::new(&Undecided, party);
    assert_eq!(
        undecided.admit(
            AccessAction::Read,
            &record,
            Some(Capabilities::read()),
            RequestShape::default()
        ),
        Err(PairedRefusal::Unavailable)
    );
    for action in [AccessAction::List, AccessAction::Write] {
        assert_eq!(
            undecided.admit_catalogue(action),
            Err(PairedRefusal::Unavailable)
        );
    }
}

/// Role, organization, owner and deletion remain separate policy facts.
/// Paired readers have their grant-specific read path instead of this action.
#[test]
fn review_notices_use_current_membership_and_live_organization_ownership() {
    let policy = policy();
    for membership in [MembershipRole::Admin, MembershipRole::Member] {
        for same_organization in [false, true] {
            for owns in [false, true] {
                for deleted in [false, true] {
                    let org = organization(if same_organization { "org" } else { "other" });
                    let who = principal(if owns { "owner" } else { "surface" });
                    let conversation = conversation("org", "owner", deleted);
                    let decision = policy.evaluate(&AccessAsk {
                        subject: AccessSubject::ReviewRecipient {
                            organization: &org,
                            principal: &who,
                            membership,
                            app_namespace: &nessa_auth::domain::AppNamespace::DEFAULT,
                        },
                        action: AccessAction::ReviewNotice,
                        resource: on(&conversation),
                        held: None,
                        request: RequestShape::default(),
                        target: None,
                    });
                    assert_ne!(decision, AccessDecision::Deny(AccessDenial::Unavailable));
                    assert_eq!(allowed(&decision), same_organization && !deleted &&
                        (owns || membership == MembershipRole::Admin),
                        "{membership:?}, same org={same_organization}, owns={owns}, deleted={deleted}");
                }
            }
        }
    }
}

/// Agent delegation is its own Cedar question; a grant origin cannot inherit
/// the metadata owner's cross-thread authority, even on a matching account.
#[test]
fn agent_tools_require_an_owner_origin_and_matching_live_source_owner() {
    let policy = policy();
    let org = organization("org");
    let owner = principal("owner");
    for owner_initiated in [false, true] {
        for same_owner in [false, true] {
            for same_org in [false, true] {
                for deleted in [false, true] {
                    let source = conversation(
                        if same_org { "org" } else { "other" },
                        if same_owner { "owner" } else { "other" },
                        deleted,
                    );
                    let decision = policy.evaluate(&AccessAsk {
                        subject: AccessSubject::AgentTurn {
                            organization: &org,
                            principal: &owner,
                            owner_initiated,
                            conversation: "source",
                            is_helper: false,
                        },
                        action: AccessAction::AgentTools,
                        resource: AccessResource::of(&source),
                        held: None,
                        request: RequestShape::default(),
                        target: None,
                    });
                    assert_eq!(
                        allowed(&decision),
                        owner_initiated && same_owner && same_org && !deleted
                    );
                }
            }
        }
    }
}

/// A turn another agent started reads where the owner's turns came from, and
/// still holds none of the owner's other agent tools. Another owner's
/// conversation, and a deleted one, it cannot read.
#[test]
fn an_agent_started_turn_reads_turns_but_holds_no_other_agent_tool() {
    let policy = policy();
    let (org, owner) = (organization("org"), principal("owner"));
    let ask = |action, conversation: &Conversation, owner_initiated| {
        policy.evaluate(&AccessAsk {
            subject: AccessSubject::AgentTurn {
                organization: &org,
                principal: &owner,
                owner_initiated,
                conversation: "source",
                is_helper: false,
            },
            action,
            resource: on(conversation),
            held: None,
            request: RequestShape::default(),
            target: None,
        })
    };
    let live = conversation("org", "owner", false);
    assert!(matches!(
        ask(AccessAction::ReadTurns, &live, false),
        AccessDecision::Allow { .. }
    ));
    assert!(matches!(
        ask(AccessAction::ReadTurns, &live, true),
        AccessDecision::Allow { .. }
    ));
    assert!(matches!(
        ask(AccessAction::AgentTools, &live, false),
        AccessDecision::Deny(_)
    ));
    let others = conversation("org", "someone-else", false);
    assert!(matches!(
        ask(AccessAction::ReadTurns, &others, false),
        AccessDecision::Deny(_)
    ));
    let deleted = conversation("org", "owner", true);
    assert!(matches!(
        ask(AccessAction::ReadTurns, &deleted, false),
        AccessDecision::Deny(_)
    ));
}

/// Any turn of the owner's agents asks the owner a question, one another
/// agent started included (a coordinator woken by a thread's report), and
/// only in the owner's own conversation that is not deleted.
#[test]
fn any_turn_of_the_owners_asks_the_owner() {
    let policy = policy();
    let (org, owner) = (organization("org"), principal("owner"));
    let ask = |conversation: &Conversation, owner_initiated| {
        policy.evaluate(&AccessAsk {
            subject: AccessSubject::AgentTurn {
                organization: &org,
                principal: &owner,
                owner_initiated,
                conversation: "source",
                is_helper: false,
            },
            action: AccessAction::AskOwner,
            resource: on(conversation),
            held: None,
            request: RequestShape::default(),
            target: None,
        })
    };
    let live = conversation("org", "owner", false);
    for owner_initiated in [true, false] {
        assert_eq!(
            allowed_by(&ask(&live, owner_initiated)),
            Some(&["owner.ask_owner".to_owned()][..])
        );
    }
    assert!(!allowed(&ask(
        &conversation("org", "someone-else", false),
        false
    )));
    assert!(!allowed(&ask(
        &conversation("elsewhere", "owner", false),
        true
    )));
    assert!(!allowed(&ask(&conversation("org", "owner", true), true)));
}

/// Only a turn the owner started asks to raise the owner's access, and only
/// in the owner's own conversation that is not deleted: a turn another agent
/// started may ask a question, never put the red card in front of the owner.
#[test]
fn only_a_turn_the_owner_started_asks_to_raise_access() {
    let policy = policy();
    let (org, owner) = (organization("org"), principal("owner"));
    let ask = |conversation: &Conversation, owner_initiated| {
        policy.evaluate(&AccessAsk {
            subject: AccessSubject::AgentTurn {
                organization: &org,
                principal: &owner,
                owner_initiated,
                conversation: "source",
                is_helper: false,
            },
            action: AccessAction::RequestAccess,
            resource: on(conversation),
            held: None,
            request: RequestShape::default(),
            target: None,
        })
    };
    let live = conversation("org", "owner", false);
    assert_eq!(
        allowed_by(&ask(&live, true)),
        Some(&["owner.request_access".to_owned()][..])
    );
    assert!(!allowed(&ask(&live, false)));
    assert!(!allowed(&ask(
        &conversation("org", "someone-else", false),
        true
    )));
    assert!(!allowed(&ask(
        &conversation("elsewhere", "owner", false),
        true
    )));
    assert!(!allowed(&ask(&conversation("org", "owner", true), true)));
}

/// A turn the owner started closes only a thread its own thread created, as
/// the spawn's record says: not one another thread created, not one no agent
/// created, and not from a turn another agent started.
#[test]
fn a_turn_closes_only_a_thread_its_own_thread_created() {
    let policy = policy();
    let (org, owner) = (organization("org"), principal("owner"));
    let child = conversation("org", "owner", false);
    let ask = |conversation: &Conversation, created_by, owner_initiated| {
        allowed(&policy.evaluate(&AccessAsk {
            subject: AccessSubject::AgentTurn {
                organization: &org,
                principal: &owner,
                owner_initiated,
                conversation: "parent",
                is_helper: false,
            },
            action: AccessAction::CloseCreated,
            resource: AccessResource::created(conversation, created_by),
            held: None,
            request: RequestShape::default(),
            target: None,
        }))
    };
    assert!(ask(&child, Some("parent"), true));
    assert!(
        !ask(&child, Some("another"), true),
        "another thread's child"
    );
    assert!(!ask(&child, None, true), "a thread no agent created");
    assert!(
        !ask(&child, Some("parent"), false),
        "a turn an agent started"
    );
    let others = conversation("org", "someone-else", false);
    assert!(
        !ask(&others, Some("parent"), true),
        "another owner's thread"
    );
    let deleted = conversation("org", "owner", true);
    assert!(!ask(&deleted, Some("parent"), true), "a deleted thread");
}

#[test]
fn only_the_lead_reads_and_messages_its_projects_chats() {
    let policy = policy();
    let (org, elsewhere) = (organization("org"), organization("elsewhere"));
    let (owner, someone) = (principal("owner"), principal("someone"));
    let live = conversation("org", "owner", false);
    let ask =
        |action, chat: &Conversation, lead, organization, principal, owner_initiated, is_helper| {
            policy.evaluate(&AccessAsk {
                subject: AccessSubject::AgentTurn {
                    organization,
                    principal,
                    owner_initiated,
                    conversation: "lead",
                    is_helper,
                },
                action,
                resource: AccessResource::in_project_of(chat, lead),
                held: None,
                request: RequestShape::default(),
                target: None,
            })
        };
    let cases = [
        (AccessAction::ReadProject, "owner.read_project"),
        (AccessAction::MessageProject, "owner.message_project"),
    ];
    for (owner_initiated, (action, permit)) in [true, false]
        .into_iter()
        .flat_map(|initiated| cases.map(|case| (initiated, case)))
    {
        assert_eq!(
            allowed_by(&ask(
                action,
                &live,
                Some("lead"),
                &org,
                &owner,
                owner_initiated,
                false
            )),
            Some(&[permit.to_owned()][..])
        );
        for (chat, lead, organization, principal, is_helper) in [
            (&live, Some("another"), &org, &owner, false),
            (&live, None, &org, &owner, false),
            (&live, Some("lead"), &org, &someone, false),
            (&live, Some("lead"), &elsewhere, &owner, false),
            (&live, Some("lead"), &org, &owner, true),
            (
                &conversation("org", "owner", true),
                Some("lead"),
                &org,
                &owner,
                false,
            ),
            (
                &conversation("org", "someone", false),
                Some("lead"),
                &org,
                &owner,
                false,
            ),
            (
                &conversation("org", "owner", false)
                    .with_role(nessa_conversation::domain::ConversationRole::DecisionHelper),
                Some("lead"),
                &org,
                &owner,
                false,
            ),
        ] {
            assert!(!allowed(&ask(
                action,
                chat,
                lead,
                organization,
                principal,
                owner_initiated,
                is_helper
            )));
        }
    }
    let own_words = |lead, person_words| {
        policy.evaluate(&AccessAsk {
            subject: AccessSubject::AgentTurn {
                organization: &org,
                principal: &owner,
                owner_initiated: false,
                conversation: "lead",
                is_helper: false,
            },
            action: AccessAction::MessageProject,
            resource: AccessResource::in_project_of(&live, lead),
            held: None,
            request: RequestShape {
                person_words,
                ..RequestShape::default()
            },
            target: None,
        })
    };
    assert!(allowed(&own_words(Some("lead"), false)));
    assert_eq!(
        own_words(Some("lead"), true),
        AccessDecision::Deny(AccessDenial::Forbidden {
            policies: vec!["agent.message_project_own_words".to_owned()]
        })
    );
    for lead in [Some("another"), None] {
        assert_eq!(
            own_words(lead, true),
            AccessDecision::Deny(AccessDenial::NotPermitted)
        );
    }
    for (action, _) in cases {
        assert!(!allowed(&person(&policy, action, &live, "org", "owner")));
    }
}

#[test]
fn a_turn_starts_a_thread_at_most_at_its_own_access() {
    let policy = policy();
    let (org, owner) = (organization("org"), principal("owner"));
    let live = conversation("org", "owner", false);
    let ask = |conversation: &Conversation, access: Option<ThreadAccess>, owner_initiated| {
        allowed(&policy.evaluate(&AccessAsk {
            subject: AccessSubject::AgentTurn {
                organization: &org,
                principal: &owner,
                owner_initiated,
                conversation: "parent",
                is_helper: false,
            },
            action: AccessAction::StartThread,
            resource: AccessResource::of(conversation),
            held: None,
            request: RequestShape {
                thread_access: access,
                ..RequestShape::default()
            },
            target: None,
        }))
    };
    let order = ["ask", "auto", "full"];
    for (asked_at, asked) in order.iter().enumerate() {
        for (current_at, current) in order.iter().enumerate() {
            let access = Some(ThreadAccess {
                asked,
                current,
                elsewhere: false,
            });
            assert_eq!(
                ask(&live, access, true),
                asked_at <= current_at,
                "{asked} from a chat at {current}"
            );
        }
    }
    let at_full = Some(ThreadAccess {
        asked: "ask",
        current: "full",
        elsewhere: false,
    });
    assert!(!ask(&live, None, true), "no access asked");
    assert!(!ask(&live, at_full, false), "a turn an agent started");
    assert!(
        !ask(&conversation("org", "someone-else", false), at_full, true),
        "another owner's chat"
    );
    assert!(
        !ask(&conversation("org", "owner", true), at_full, true),
        "a deleted chat"
    );
    assert!(
        !ask(
            &live,
            Some(ThreadAccess {
                asked: "unknown",
                current: "full",
                elsewhere: false,
            }),
            true
        ),
        "an access the policy does not know"
    );
}

#[test]
fn spec_away_008_only_a_chat_that_may_act_alone_starts_a_thread_elsewhere() {
    let policy = policy();
    let (org, owner) = (organization("org"), principal("owner"));
    let live = conversation("org", "owner", false);
    let an_apps =
        conversation("org", "owner", false).in_project_made_for(Some(principal("app-notes")));
    let ask = |live: &Conversation, asked: &'static str, current: &'static str| {
        policy.evaluate(&AccessAsk {
            subject: AccessSubject::AgentTurn {
                organization: &org,
                principal: &owner,
                owner_initiated: true,
                conversation: "parent",
                is_helper: false,
            },
            action: AccessAction::StartThread,
            resource: AccessResource::of(live),
            held: None,
            request: RequestShape {
                thread_access: Some(ThreadAccess {
                    asked,
                    current,
                    elsewhere: true,
                }),
                ..RequestShape::default()
            },
            target: None,
        })
    };
    let order = ["ask", "auto", "full"];
    for (asked_at, asked) in order.iter().enumerate() {
        for (current_at, current) in order.iter().enumerate() {
            assert_eq!(
                allowed(&ask(&live, asked, current)),
                asked_at > 0 && asked_at <= current_at,
                "{asked} from a chat at {current}"
            );
            assert!(!allowed(&ask(&an_apps, asked, current)), "an app's chat");
        }
    }
}

#[test]
fn app_namespace_isolation_denies_cross_namespace_owner_actions() {
    use nessa_auth::domain::AppNamespace;

    let policy = policy();
    let (org, owner) = (organization("org"), principal("owner"));
    let default_ns = AppNamespace::DEFAULT;
    let ext_a = AppNamespace::extension("tracker-a").unwrap();
    let ext_b = AppNamespace::extension("tracker-b").unwrap();

    let live_default = conversation("org", "owner", false);
    let live_ext_a = conversation("org", "owner", false).with_app_namespace(ext_a.clone());
    let deleted_ext_a = conversation("org", "owner", true).with_app_namespace(ext_a.clone());

    for action in [
        AccessAction::Locate,
        AccessAction::Act,
        AccessAction::Read,
        AccessAction::ArtifactRead,
        AccessAction::TerminalUse,
    ] {
        // Matching namespaces are permitted (both built-in Nessa and extensions).
        assert!(
            allowed(&policy.evaluate(&AccessAsk::person_in(
                action,
                &live_default,
                &org,
                &owner,
                &default_ns,
            ))),
            "same default namespace allows {action:?}"
        );
        assert!(
            allowed(&policy.evaluate(&AccessAsk::person_in(
                action,
                &live_ext_a,
                &org,
                &owner,
                &ext_a,
            ))),
            "same extension namespace allows {action:?}"
        );
        // Cross-namespace access is denied in all directions.
        assert!(
            !allowed(&policy.evaluate(&AccessAsk::person_in(
                action,
                &live_default,
                &org,
                &owner,
                &ext_a,
            ))),
            "extension cannot access default nessa conversation for {action:?}"
        );
        assert!(
            !allowed(&policy.evaluate(&AccessAsk::person_in(
                action,
                &live_ext_a,
                &org,
                &owner,
                &default_ns,
            ))),
            "default nessa cannot access extension conversation for {action:?}"
        );
        assert!(
            !allowed(&policy.evaluate(&AccessAsk::person_in(
                action,
                &live_ext_a,
                &org,
                &owner,
                &ext_b,
            ))),
            "extension B cannot access extension A conversation for {action:?}"
        );
    }

    // Deleted conversation erase also requires matching namespace.
    assert!(allowed(&policy.evaluate(&AccessAsk::person_in(
        AccessAction::Erase,
        &deleted_ext_a,
        &org,
        &owner,
        &ext_a,
    ))));
    assert!(!allowed(&policy.evaluate(&AccessAsk::person_in(
        AccessAction::Erase,
        &deleted_ext_a,
        &org,
        &owner,
        &default_ns,
    ))));

    // Catalogue actions require matching namespace.
    for action in [
        AccessAction::List,
        AccessAction::ChannelCreate,
        AccessAction::ChannelList,
        AccessAction::TerminalUse,
    ] {
        let ask = |caller_ns: &AppNamespace, cat_ns: &AppNamespace| {
            allowed(&policy.evaluate(&AccessAsk {
                subject: AccessSubject::Person {
                    organization: &org,
                    principal: &owner,
                    app_namespace: caller_ns,
                },
                action,
                resource: AccessResource::Catalogue {
                    owner: &nessa_auth::domain::Owner::person(org.clone(), owner.clone()),
                    app_namespace: cat_ns,
                },
                held: None,
                request: RequestShape::default(),
                target: None,
            }))
        };
        assert!(ask(&default_ns, &default_ns));
        assert!(ask(&ext_a, &ext_a));
        assert!(!ask(&ext_a, &default_ns));
        assert!(!ask(&default_ns, &ext_a));
        assert!(!ask(&ext_b, &ext_a));
    }

    // Owner share management (Unshare, Shares) requires matching namespace.
    for action in [AccessAction::Unshare, AccessAction::Shares] {
        assert!(allowed(&policy.evaluate(&AccessAsk::person_in(
            action,
            &live_ext_a,
            &org,
            &owner,
            &ext_a,
        ))));
        assert!(!allowed(&policy.evaluate(&AccessAsk::person_in(
            action,
            &live_ext_a,
            &org,
            &owner,
            &default_ns,
        ))));
        assert!(!allowed(&policy.evaluate(&AccessAsk::person_in(
            action,
            &live_default,
            &org,
            &owner,
            &ext_a,
        ))));
    }

    // Review notices (both owner and admin) require matching namespace.
    for membership in [MembershipRole::Member, MembershipRole::Admin] {
        let review = |recipient_ns: &AppNamespace, target: &Conversation| {
            allowed(&policy.evaluate(&AccessAsk {
                subject: AccessSubject::ReviewRecipient {
                    organization: &org,
                    principal: &owner,
                    membership,
                    app_namespace: recipient_ns,
                },
                action: AccessAction::ReviewNotice,
                resource: AccessResource::of(target),
                held: None,
                request: RequestShape::default(),
                target: None,
            }))
        };
        assert!(review(&default_ns, &live_default));
        assert!(review(&ext_a, &live_ext_a));
        assert!(!review(&default_ns, &live_ext_a));
        assert!(!review(&ext_a, &live_default));
        assert!(!review(&ext_b, &live_ext_a));
    }
}

/// Changes read the owner's disk, untracked files included: the owner and
/// any turn of the owner's agent, never a paired reader or a peer, and
/// never in a deleted conversation.
#[test]
fn changes_are_the_owners_and_the_owners_agents_and_nobody_elses() {
    let policy = policy();
    let live = conversation("org", "owner", false);
    let deleted = conversation("org", "owner", true);
    for (action, owner_rule, agent_rule) in [
        (
            AccessAction::ChangesRead,
            "owner.changes_read",
            "agent.changes_read",
        ),
        (
            AccessAction::ChangesGuideWrite,
            "owner.changes_guide_write",
            "agent.changes_guide_write",
        ),
    ] {
        assert_eq!(
            allowed_by(&person(&policy, action, &live, "org", "owner")),
            Some(&[owner_rule.to_owned()][..])
        );
        assert!(!allowed(&person(&policy, action, &deleted, "org", "owner")));
        assert!(!allowed(&person(&policy, action, &live, "org", "someone")));
        assert!(!allowed(&person(&policy, action, &live, "other", "owner")));
        let (org, owner) = (organization("org"), principal("owner"));
        let turn = |conversation: &Conversation, owner_initiated| {
            policy.evaluate(&AccessAsk {
                subject: AccessSubject::AgentTurn {
                    organization: &org,
                    principal: &owner,
                    owner_initiated,
                    conversation: "source",
                    is_helper: false,
                },
                action,
                resource: on(conversation),
                held: None,
                request: RequestShape::default(),
                target: None,
            })
        };
        for owner_initiated in [true, false] {
            assert_eq!(
                allowed_by(&turn(&live, owner_initiated)),
                Some(&[agent_rule.to_owned()][..])
            );
        }
        assert!(!allowed(&turn(&deleted, true)));
        assert!(!allowed(&turn(
            &conversation("org", "someone", false),
            true
        )));
        for facts in [
            Paired::default(),
            Paired {
                held: Some(Capabilities::drive()),
                ..Paired::default()
            },
            Paired {
                signed_in_as: "gateway:peer",
                ..Paired::default()
            },
        ] {
            assert!(!allowed(&paired(&policy, action, on(&live), &facts)));
        }
    }
}

/// conversation, and by nobody else: not a person, not a paired reader, not
/// another owner's turn, not in a deleted conversation.
#[test]
fn only_the_owners_agent_writes_the_plan() {
    only_the_owners_agent_may(AccessAction::PlanWrite);
}

#[test]
fn only_the_owners_agent_posts() {
    only_the_owners_agent_may(AccessAction::Post);
}

fn only_the_owners_agent_may(action: AccessAction) {
    let policy = policy();
    let live = conversation("org", "owner", false);
    let deleted = conversation("org", "owner", true);
    let (org, owner, someone) = (
        organization("org"),
        principal("owner"),
        principal("someone"),
    );
    let turn = |principal, conversation: &Conversation, owner_initiated| {
        policy.evaluate(&AccessAsk {
            subject: AccessSubject::AgentTurn {
                organization: &org,
                principal,
                owner_initiated,
                conversation: "source",
                is_helper: false,
            },
            action,
            resource: on(conversation),
            held: None,
            request: RequestShape::default(),
            target: None,
        })
    };
    for owner_initiated in [true, false] {
        assert_eq!(
            allowed_by(&turn(&owner, &live, owner_initiated)),
            Some(&["agent.plan_and_post".to_owned()][..])
        );
        assert!(!allowed(&turn(&owner, &deleted, owner_initiated)));
        assert!(!allowed(&turn(&someone, &live, owner_initiated)));
    }
    assert!(!allowed(&person(&policy, action, &live, "org", "owner")));
    assert!(!allowed(&paired(
        &policy,
        action,
        on(&live),
        &Paired::default()
    )));
}

#[test]
fn a_turn_publishes_a_file_only_to_its_owners_live_conversation() {
    let policy = policy();
    let (org, elsewhere, owner) = (
        organization("org"),
        organization("elsewhere"),
        principal("owner"),
    );
    let ask = |organization, conversation: &Conversation, owner_initiated| {
        policy.evaluate(&AccessAsk {
            subject: AccessSubject::AgentTurn {
                organization,
                principal: &owner,
                owner_initiated,
                conversation: "source",
                is_helper: false,
            },
            action: AccessAction::PublishFile,
            resource: on(conversation),
            held: None,
            request: RequestShape::default(),
            target: None,
        })
    };
    let live = conversation("org", "owner", false);
    for owner_initiated in [true, false] {
        assert!(matches!(
            ask(&org, &live, owner_initiated),
            AccessDecision::Allow { .. }
        ));
    }
    assert!(matches!(
        ask(&elsewhere, &live, true),
        AccessDecision::Deny(_)
    ));
    let others = conversation("org", "someone-else", false);
    assert!(matches!(ask(&org, &others, true), AccessDecision::Deny(_)));
    let deleted = conversation("org", "owner", true);
    assert!(matches!(ask(&org, &deleted, true), AccessDecision::Deny(_)));
}

/// Enterprise piece 1, phase 2: content is keyed by an owner, a person or a
/// group. Every content action, for every subject a person or a paired
/// reader can be, on every resource shape, in every combination of whose
/// it is: a yes only ever reaches a person's own content in their own
/// organization (or a paired reader of that person), and a group's content
/// is refused to everyone, because no person is a member of a group yet.
#[test]
fn content_is_allowed_only_to_its_person_owner_and_never_to_a_group_yet() {
    use nessa_auth::domain::{AppNamespace, GroupId, Owner, OwnerRef};
    let policy = policy();
    let me = principal("owner");
    let home = organization("org");
    let owners = [
        Owner::person(home.clone(), me.clone()),
        Owner::person(home.clone(), principal("other")),
        Owner::person(organization("elsewhere"), me.clone()),
        Owner::new(
            home.clone(),
            OwnerRef::Group(GroupId::new("owner").unwrap()),
        ),
        Owner::new(home.clone(), OwnerRef::Group(GroupId::new("team").unwrap())),
    ];
    let held = [None, Some(Capabilities::read())];
    let mut asked = 0;
    for owner in &owners {
        let resources = [
            AccessResource::Catalogue {
                owner,
                app_namespace: &AppNamespace::DEFAULT,
            },
            AccessResource::Channel {
                id: None,
                owner,
                made_for: None,
            },
            AccessResource::Conversation {
                id: None,
                owner,
                app_namespace: &AppNamespace::DEFAULT,
                deleted: false,
                created_by: None,
                project_lead: None,
                asked_of: None,
                agent: None,
                made_for: None,
                full_access: false,
                decision_helper: false,
            },
            AccessResource::Conversation {
                id: None,
                owner,
                app_namespace: &AppNamespace::DEFAULT,
                deleted: true,
                created_by: None,
                project_lead: None,
                asked_of: None,
                agent: None,
                made_for: None,
                full_access: false,
                decision_helper: false,
            },
        ];
        let mine = owner.organization() == &home
            && owner.subject() == &nessa_auth::domain::OwnerRef::Person(me.clone());
        for resource in resources {
            for action in AccessAction::ALL {
                for held in held {
                    let subjects = [
                        AccessSubject::Person {
                            organization: &home,
                            principal: &me,
                            app_namespace: &AppNamespace::DEFAULT,
                        },
                        AccessSubject::PairedReader {
                            organization: &home,
                            signed_in_as: &me,
                            binding_owner: &me,
                            receiver: "receiver-1",
                        },
                    ];
                    for subject in subjects {
                        asked += 1;
                        let decision = policy.evaluate(&AccessAsk {
                            subject,
                            action,
                            resource,
                            held,
                            request: RequestShape::default(),
                            target: None,
                        });
                        assert!(
                            !allowed(&decision) || mine,
                            "{action:?} on {owner:?} was allowed: {decision:?}"
                        );
                    }
                }
            }
        }
    }
    assert_eq!(asked, owners.len() * 4 * AccessAction::ALL.len() * 2 * 2);
}

/// One person's closure, as the auth registry answers it: `owner` is in
/// `team` (and the root), everyone else in no group, and `broken` cannot be
/// read.
struct Closures;

impl nessa_auth::application::group_admin::GroupClosureReader for Closures {
    fn closure(
        &self,
        _: &OrganizationId,
        principal: &PrincipalId,
    ) -> Result<
        nessa_auth::application::group_admin::GroupClosure,
        nessa_auth::application::ports::AccessError,
    > {
        use nessa_auth::application::ports::AccessError;
        use nessa_auth::domain::GroupId;
        match principal.as_str() {
            "owner" => Ok(nessa_auth::application::group_admin::GroupClosure {
                revision: 1,
                groups: vec![GroupId::new("root").unwrap(), GroupId::new("team").unwrap()],
                stands_for: None,
            }),
            "broken" => Err(AccessError::Unavailable),
            "kai" | "ana" | "gone-later" => {
                Ok(nessa_auth::application::group_admin::GroupClosure {
                    revision: 1,
                    groups: Vec::new(),
                    stands_for: None,
                })
            }
            "gone" => Err(AccessError::InactiveMembership),
            _ => Err(AccessError::Denied),
        }
    }
}

/// Enterprise piece 1, phase 4: with the closure read, a person reaches
/// work a group in their closure owns, and only through what content
/// allows: a terminal or the disk's changes are a person's own machine, so a
/// group's are refused even to its members. Someone outside the group is
/// refused, and a closure that cannot be read decides nothing.
#[test]
fn a_groups_work_is_reached_through_its_members_closure_read_now() {
    use nessa_auth::domain::{AppNamespace, GroupId, Owner, OwnerRef};
    let policy = policy().with_groups(std::sync::Arc::new(Closures));
    let home = organization("org");
    let team = Owner::new(home.clone(), OwnerRef::Group(GroupId::new("team").unwrap()));
    let other = Owner::new(
        home.clone(),
        OwnerRef::Group(GroupId::new("other").unwrap()),
    );
    let ask = |who: &str, action, owner: &Owner| {
        let who = principal(who);
        policy.evaluate(&AccessAsk {
            subject: AccessSubject::Person {
                organization: &home,
                principal: &who,
                app_namespace: &AppNamespace::DEFAULT,
            },
            action,
            resource: AccessResource::Conversation {
                id: None,
                owner,
                app_namespace: &AppNamespace::DEFAULT,
                deleted: false,
                created_by: None,
                project_lead: None,
                asked_of: None,
                agent: None,
                made_for: None,
                full_access: false,
                decision_helper: false,
            },
            held: None,
            request: RequestShape::default(),
            target: None,
        })
    };
    assert!(allowed(&ask("owner", AccessAction::Read, &team)));
    assert!(allowed(&ask("owner", AccessAction::Act, &team)));
    assert!(allowed(&ask("owner", AccessAction::OwnerTransfer, &team)));
    assert!(!allowed(&ask("owner", AccessAction::Read, &other)));
    assert!(!allowed(&ask("stranger", AccessAction::Read, &team)));
    assert!(!allowed(&ask("owner", AccessAction::TerminalUse, &team)));
    assert!(!allowed(&ask("owner", AccessAction::ChangesRead, &team)));
    assert!(matches!(
        ask("broken", AccessAction::Read, &team),
        AccessDecision::Deny(AccessDenial::Unavailable)
    ));
    // A person's own work is decided without reading any closure.
    let mine = Owner::person(home.clone(), principal("broken"));
    assert!(allowed(&ask("broken", AccessAction::Read, &mine)));
    // Moving work needs the mover in the owner it goes to as well.
    let target = |who: &str, owner: &Owner| {
        let who = principal(who);
        policy.evaluate(&AccessAsk {
            subject: AccessSubject::Person {
                organization: &home,
                principal: &who,
                app_namespace: &AppNamespace::DEFAULT,
            },
            action: AccessAction::OwnerTransfer,
            resource: AccessResource::Catalogue {
                owner,
                app_namespace: &AppNamespace::DEFAULT,
            },
            held: None,
            request: RequestShape::default(),
            target: None,
        })
    };
    assert!(allowed(&target("owner", &team)));
    assert!(!allowed(&target("owner", &other)));
    assert!(!allowed(&target(
        "owner",
        &Owner::person(home.clone(), principal("other"))
    )));
    // A member who is no admin still gets the permission reviews of the
    // group's work, and only while the group is in their closure.
    let review = |who: &str, owner: &Owner| {
        let who = principal(who);
        policy.evaluate(&AccessAsk {
            subject: AccessSubject::ReviewRecipient {
                organization: &home,
                principal: &who,
                membership: MembershipRole::Member,
                app_namespace: &AppNamespace::DEFAULT,
            },
            action: AccessAction::ReviewNotice,
            resource: AccessResource::Conversation {
                id: None,
                owner,
                app_namespace: &AppNamespace::DEFAULT,
                deleted: false,
                created_by: None,
                project_lead: None,
                asked_of: None,
                agent: None,
                made_for: None,
                full_access: false,
                decision_helper: false,
            },
            held: None,
            request: RequestShape::default(),
            target: None,
        })
    };
    assert!(allowed(&review("owner", &team)));
    assert!(!allowed(&review("owner", &other)));
    assert!(!allowed(&review("stranger", &team)));
    // A question on a group's work is for the member whose turn asked it;
    // on a person's own work, for that person whoever it names.
    let answer = |who: &str, owner: &Owner, asked_of: Option<&str>| {
        let who = principal(who);
        policy.evaluate(&AccessAsk {
            subject: AccessSubject::Person {
                organization: &home,
                principal: &who,
                app_namespace: &AppNamespace::DEFAULT,
            },
            action: AccessAction::Settle,
            resource: AccessResource::Conversation {
                id: None,
                owner,
                app_namespace: &AppNamespace::DEFAULT,
                deleted: false,
                created_by: None,
                project_lead: None,
                asked_of,
                agent: None,
                made_for: None,
                full_access: false,
                decision_helper: false,
            },
            held: None,
            request: RequestShape::default(),
            target: None,
        })
    };
    assert!(allowed(&answer("owner", &team, Some("owner"))));
    assert!(!allowed(&answer("owner", &team, Some("member"))));
    assert!(!allowed(&answer("owner", &team, None)));
    assert!(!allowed(&answer("stranger", &team, Some("stranger"))));
    assert!(allowed(&answer("broken", &mine, None)));
    assert!(!allowed(&answer("owner", &mine, Some("owner"))));
}

/// The share rows that reach a resource, as the grants store answers them,
/// or a store that cannot be read.
struct Rows(Result<Vec<ShareRow>, nessa_auth::application::ports::AccessError>);

impl ShareRows for Rows {
    fn reaching(
        &self,
        _: &OrganizationId,
        _: nessa_auth::application::resource_shares::SharedResource<'_>,
    ) -> Result<Vec<ShareRow>, nessa_auth::application::ports::AccessError> {
        self.0.clone()
    }
}

fn row(
    subject: nessa_auth::domain::OwnerRef,
    role: ShareRole,
    ends_at_ms: Option<u64>,
) -> ShareRow {
    ShareRow {
        subject,
        role,
        ends_at_ms,
    }
}

fn shared(rows: Vec<ShareRow>) -> CedarConversationAccessPolicy {
    policy()
        .with_groups(std::sync::Arc::new(Closures))
        .with_shares(std::sync::Arc::new(Rows(Ok(rows))))
}

const LATER: u64 = 32_503_680_000_000;

/// Enterprise phase 8: a share lets the person or team it names read the
/// conversation and its outputs, until it ends or the conversation is
/// deleted, and nothing past reading. The rule is `share.read`.
#[test]
fn a_share_lets_its_subject_read_until_it_ends_and_nothing_more() {
    use nessa_auth::domain::{GroupId, OwnerRef};
    let kai = OwnerRef::Person(principal("kai"));
    let team = OwnerRef::Group(GroupId::new("team").unwrap());
    let live = conversation("org", "boss", false);
    for (rows, who, reads) in [
        (vec![row(kai.clone(), ShareRole::Read, None)], "kai", true),
        (
            vec![row(kai.clone(), ShareRole::Read, Some(LATER))],
            "kai",
            true,
        ),
        (
            vec![row(kai.clone(), ShareRole::Read, Some(1))],
            "kai",
            false,
        ),
        (vec![row(kai.clone(), ShareRole::Read, None)], "ana", false),
        (
            vec![row(team.clone(), ShareRole::Comment, None)],
            "owner",
            true,
        ),
        (vec![row(team.clone(), ShareRole::Use, None)], "kai", false),
        (
            vec![
                row(kai.clone(), ShareRole::Read, Some(1)),
                row(team.clone(), ShareRole::Read, None),
            ],
            "owner",
            true,
        ),
        (Vec::new(), "kai", false),
    ] {
        let policy = shared(rows.clone());
        for action in [AccessAction::Read, AccessAction::ArtifactRead] {
            let decision = person(&policy, action, &live, "org", who);
            assert_eq!(
                allowed_by(&decision).map(<[String]>::to_vec),
                reads.then(|| vec!["share.read".to_owned()]),
                "{who} {action:?} with {rows:?}"
            );
        }
        for action in AccessAction::ALL {
            if matches!(action, AccessAction::Read | AccessAction::ArtifactRead) {
                continue;
            }
            assert!(
                allowed_by(&person(&policy, action, &live, "org", who))
                    .is_none_or(|by| !by.contains(&"share.read".to_owned())),
                "{who} {action:?} with {rows:?}"
            );
        }
        assert!(!allowed(&person(
            &policy,
            AccessAction::Act,
            &live,
            "org",
            who
        )));
        assert!(!allowed(&person(
            &policy,
            AccessAction::ShareGrant,
            &live,
            "org",
            who
        )));
    }
    let policy = shared(vec![row(kai.clone(), ShareRole::Read, None)]);
    assert!(!allowed(&person(
        &policy,
        AccessAction::Read,
        &conversation("org", "boss", true),
        "org",
        "kai"
    )));
    assert!(!allowed(&person(
        &policy,
        AccessAction::Read,
        &live,
        "elsewhere",
        "kai"
    )));
}

/// The rows are read only after the owner rules refuse a person's read of
/// one resource named by its id: an owner, an action no share gives, and an
/// ask with no id never read them, so a store that cannot be read refuses
/// only the reads it would have decided.
#[test]
fn share_rows_are_read_only_for_a_persons_read_of_one_resource() {
    use nessa_auth::domain::AppNamespace;
    let policy = policy().with_shares(std::sync::Arc::new(Rows(Err(
        nessa_auth::application::ports::AccessError::Unavailable,
    ))));
    let live = conversation("org", "boss", false);
    assert_eq!(
        person(&policy, AccessAction::Read, &live, "org", "kai"),
        AccessDecision::Deny(AccessDenial::Unavailable)
    );
    assert!(allowed(&person(
        &policy,
        AccessAction::Read,
        &live,
        "org",
        "boss"
    )));
    assert_eq!(
        person(&policy, AccessAction::Act, &live, "org", "kai"),
        AccessDecision::Deny(AccessDenial::NotPermitted)
    );
    let (org, kai) = (organization("org"), principal("kai"));
    let owner = nessa_auth::domain::Owner::person(org.clone(), principal("boss"));
    let decision = policy.evaluate(&AccessAsk {
        subject: AccessSubject::Person {
            organization: &org,
            principal: &kai,
            app_namespace: &AppNamespace::DEFAULT,
        },
        action: AccessAction::Read,
        resource: AccessResource::Conversation {
            id: None,
            owner: &owner,
            app_namespace: &AppNamespace::DEFAULT,
            deleted: false,
            created_by: None,
            project_lead: None,
            asked_of: None,
            agent: None,
            made_for: None,
            full_access: false,
            decision_helper: false,
        },
        held: None,
        request: RequestShape::default(),
        target: None,
    });
    assert_eq!(decision, AccessDecision::Deny(AccessDenial::NotPermitted));
}

/// Only who owns a chat or project shares it or manages its shares; a
/// person it is shared with does neither. A deleted chat takes no new
/// share.
#[test]
fn only_the_owner_grants_and_manages_shares() {
    use nessa_auth::domain::OwnerRef;
    let policy = shared(vec![row(
        OwnerRef::Person(principal("kai")),
        ShareRole::Use,
        None,
    )]);
    let live = conversation("org", "boss", false);
    let deleted = conversation("org", "boss", true);
    let kai = OwnerRef::Person(principal("kai"));
    let ask = |action, conversation: &Conversation, who: &str, grantee: Option<&OwnerRef>| {
        let (org, who) = (organization("org"), principal(who));
        policy.evaluate(&AccessAsk {
            request: RequestShape {
                grantee,
                ..RequestShape::default()
            },
            ..AccessAsk::person(action, conversation, &org, &who)
        })
    };
    for (action, rule, grantee) in [
        (AccessAction::ShareGrant, "owner.share_grant", Some(&kai)),
        (AccessAction::ShareManage, "owner.share_manage", None),
    ] {
        assert_eq!(
            allowed_by(&ask(action, &live, "boss", grantee)),
            Some(&[rule.to_owned()][..])
        );
        assert!(!allowed(&ask(action, &live, "kai", grantee)));
        assert_eq!(
            allowed(&ask(action, &deleted, "boss", grantee)),
            action == AccessAction::ShareManage,
            "a deleted chat takes no new share, and its owner still removes old ones"
        );
    }
    let boss = OwnerRef::Person(principal("boss"));
    assert!(
        !allowed(&ask(AccessAction::ShareGrant, &live, "boss", Some(&boss))),
        "an owner grants no share to themselves"
    );
    assert!(
        !allowed(&ask(AccessAction::ShareGrant, &live, "boss", None)),
        "a grant that names no one is refused"
    );
    assert!(
        allowed(&ask(
            AccessAction::ShareGrant,
            &live,
            "boss",
            Some(&OwnerRef::Group(
                nessa_auth::domain::GroupId::new("team").unwrap()
            ))
        )),
        "an owner shares with a team"
    );
}

/// Kai's closure: in `team` or in no group.
struct KaiInTeam(bool);

impl nessa_auth::application::group_admin::GroupClosureReader for KaiInTeam {
    fn closure(
        &self,
        _: &OrganizationId,
        _: &PrincipalId,
    ) -> Result<
        nessa_auth::application::group_admin::GroupClosure,
        nessa_auth::application::ports::AccessError,
    > {
        let groups = if self.0 {
            vec![nessa_auth::domain::GroupId::new("team").unwrap()]
        } else {
            Vec::new()
        };
        Ok(nessa_auth::application::group_admin::GroupClosure {
            revision: 1,
            groups,
            stands_for: None,
        })
    }
}

/// `ResourceShare.tla`'s `Truth`, asked of the checked-in Cedar policy in
/// every state of the two rows the model follows (one naming Kai, one naming
/// a team), whether Kai is in the team, whether the chat is deleted, whether
/// the chat's agent runs on an API key, and what is asked: Kai reads while a
/// row naming Kai, or a team Kai is in, has not ended; comments while such a
/// row gives comment or use; drives while such a row gives use and the agent
/// runs on an API key; and nothing a share gives lets Kai act as the owner.
#[test]
fn every_share_state_answers_as_resource_share_tla_says() {
    use nessa_auth::domain::{GroupId, OwnerRef};
    #[derive(Clone, Copy, Debug)]
    enum End {
        Never,
        Past,
        Later,
    }
    let roles = [
        None,
        Some(ShareRole::Read),
        Some(ShareRole::Comment),
        Some(ShareRole::Use),
    ];
    let ends = [End::Never, End::Past, End::Later];
    let at = |end: End| match end {
        End::Never => None,
        End::Past => Some(1),
        End::Later => Some(LATER),
    };
    let gives = |role: Option<ShareRole>, want: &str| match (role, want) {
        (None, _) => false,
        (Some(_), "read") => true,
        (Some(ShareRole::Comment | ShareRole::Use), "comment") => true,
        (Some(ShareRole::Use), "drive") => true,
        _ => false,
    };
    let mut asked = 0;
    for kai_role in roles {
        for kai_end in ends {
            for team_role in roles {
                for team_end in ends {
                    for in_team in [false, true] {
                        for deleted in [false, true] {
                            for api_key in [false, true] {
                                let mut rows = Vec::new();
                                if let Some(role) = kai_role {
                                    rows.push(row(
                                        OwnerRef::Person(principal("kai")),
                                        role,
                                        at(kai_end),
                                    ));
                                }
                                if let Some(role) = team_role {
                                    rows.push(row(
                                        OwnerRef::Group(GroupId::new("team").unwrap()),
                                        role,
                                        at(team_end),
                                    ));
                                }
                                let policy = policy()
                                    .with_groups(std::sync::Arc::new(KaiInTeam(in_team)))
                                    .with_shares(std::sync::Arc::new(Rows(Ok(rows.clone()))))
                                    .with_billings(std::sync::Arc::new(Billed(api_key)));
                                let live =
                                    |role: Option<ShareRole>, end: End, holds: bool, want: &str| {
                                        gives(role, want) && holds && !matches!(end, End::Past)
                                    };
                                let truth = |want: &str| {
                                    !deleted
                                        && (want == "read" || want == "comment" || api_key)
                                        && (live(kai_role, kai_end, true, want)
                                            || live(team_role, team_end, in_team, want))
                                };
                                let chat = conversation("org", "boss", deleted);
                                for (action, want) in [
                                    (AccessAction::Read, "read"),
                                    (AccessAction::ArtifactRead, "read"),
                                    (AccessAction::Comment, "comment"),
                                    (AccessAction::Drive, "drive"),
                                ] {
                                    asked += 1;
                                    assert_eq!(
                                        allowed(&person(&policy, action, &chat, "org", "kai")),
                                        truth(want),
                                        "{action:?} {rows:?} in_team={in_team} deleted={deleted} api_key={api_key}"
                                    );
                                }
                                for action in [
                                    AccessAction::Act,
                                    AccessAction::ShareGrant,
                                    AccessAction::ShareManage,
                                    AccessAction::Erase,
                                ] {
                                    asked += 1;
                                    assert!(
                                        !allowed(&person(&policy, action, &chat, "org", "kai")),
                                        "{action:?} {rows:?}"
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    assert_eq!(asked, 12 * 12 * 2 * 2 * 2 * 8);
}

/// A use share drives nothing when what the agent runs on cannot be read,
/// or when no reader of it is bound.
#[test]
fn a_use_share_drives_nothing_when_the_agent_billing_is_unknown() {
    let rows = vec![row(
        nessa_auth::domain::OwnerRef::Person(principal("kai")),
        ShareRole::Use,
        None,
    )];
    let chat = conversation("org", "boss", false);
    let unbound = policy()
        .with_groups(std::sync::Arc::new(KaiInTeam(false)))
        .with_shares(std::sync::Arc::new(Rows(Ok(rows.clone()))));
    assert!(!allowed(&person(
        &unbound,
        AccessAction::Drive,
        &chat,
        "org",
        "kai"
    )));
    assert!(allowed(&person(
        &unbound,
        AccessAction::Comment,
        &chat,
        "org",
        "kai"
    )));
    let failing = policy()
        .with_groups(std::sync::Arc::new(KaiInTeam(false)))
        .with_shares(std::sync::Arc::new(Rows(Ok(rows))))
        .with_billings(std::sync::Arc::new(BillingUnreadable));
    assert!(matches!(
        person(&failing, AccessAction::Drive, &chat, "org", "kai"),
        AccessDecision::Deny(AccessDenial::Unavailable)
    ));
}

struct Billed(bool);

impl AgentBillings for Billed {
    fn billing(
        &self,
        _: Option<&ConversationId>,
        _: &Owner,
        _: AgentId,
    ) -> Result<AgentBilling, nessa_auth::application::ports::AccessError> {
        Ok(if self.0 {
            AgentBilling::ApiKey
        } else {
            AgentBilling::Subscription
        })
    }
}

struct BillingUnreadable;

impl AgentBillings for BillingUnreadable {
    fn billing(
        &self,
        _: Option<&ConversationId>,
        _: &Owner,
        _: AgentId,
    ) -> Result<AgentBilling, nessa_auth::application::ports::AccessError> {
        Err(nessa_auth::application::ports::AccessError::Unavailable)
    }
}

/// A shared turn's question is answered by the person it was asked of, and
/// only while a use share on an API key still lets them use the chat; the
/// owner does not answer it, and the person answers no question asked of
/// someone else.
#[test]
fn a_shared_turns_question_is_answered_only_by_its_person() {
    let rows = vec![row(
        nessa_auth::domain::OwnerRef::Person(principal("kai")),
        ShareRole::Use,
        None,
    )];
    let chat = conversation("org", "boss", false);
    let shared = |api_key| {
        policy()
            .with_groups(std::sync::Arc::new(KaiInTeam(false)))
            .with_shares(std::sync::Arc::new(Rows(Ok(rows.clone()))))
            .with_billings(std::sync::Arc::new(Billed(api_key)))
    };
    let answers = |policy: &CedarConversationAccessPolicy, who: &str, asked_of: &str| {
        let (org, who) = (organization("org"), principal(who));
        let mut ask = AccessAsk::person(AccessAction::Settle, &chat, &org, &who);
        ask.resource = AccessResource::asked(&chat, Some(asked_of));
        allowed(&policy.evaluate(&ask))
    };
    assert!(answers(&shared(true), "kai", "kai"));
    assert!(!answers(&shared(false), "kai", "kai"));
    assert!(!answers(&shared(true), "boss", "kai"));
    assert!(!answers(&shared(true), "kai", "boss"));
    assert!(answers(&shared(true), "boss", "boss"));
}

/// A caller that opens a chat as its owner for the person a share admitted
/// answers as that person: every ask routed through [`OwnerAccess::asked_of`]
/// (lists, the question card, answers) sees their questions and not the owner's.
#[test]
fn an_owner_opened_caller_for_a_shared_person_answers_as_that_person() {
    let rows = vec![row(
        nessa_auth::domain::OwnerRef::Person(principal("kai")),
        ShareRole::Use,
        None,
    )];
    let chat = conversation("org", "boss", false);
    let policy = policy()
        .with_groups(std::sync::Arc::new(KaiInTeam(false)))
        .with_shares(std::sync::Arc::new(Rows(Ok(rows))))
        .with_billings(std::sync::Arc::new(Billed(true)));
    let access = OwnerAccess::new(&policy);
    let opened = |person: Option<&str>| crate::application::ConversationCaller {
        organization_id: organization("org"),
        principal_id: principal("boss"),
        surface_id: "panel".into(),
        action_id: "request".into(),
        person: person.map(principal),
    };
    assert!(access
        .asked_of(&chat, Some("kai"), &opened(Some("kai")))
        .unwrap()
        .is_some());
    assert!(!access
        .asked_of(&chat, Some("boss"), &opened(Some("kai")))
        .unwrap()
        .is_some());
    assert!(!access
        .asked_of(&chat, Some("kai"), &opened(None))
        .unwrap()
        .is_some());
    assert!(access
        .asked_of(&chat, Some("boss"), &opened(None))
        .unwrap()
        .is_some());
}

/// A share reaches only an active member: someone whose membership ended
/// holds no share, not even one naming them directly, so the per-call check
/// and the settle pass both refuse them.
#[test]
fn a_share_reaches_no_one_whose_membership_ended() {
    use nessa_auth::domain::OwnerRef;
    let live = conversation("org", "boss", false);
    for (who, reaches) in [("gone-later", true), ("gone", false)] {
        let policy = shared(vec![row(
            OwnerRef::Person(principal(who)),
            ShareRole::Read,
            None,
        )]);
        assert_eq!(
            allowed(&person(&policy, AccessAction::Read, &live, "org", who)),
            reaches,
            "{who}"
        );
    }
}

#[test]
fn a_surface_standing_for_a_person_reaches_chats_shared_with_that_person() {
    use nessa_auth::application::group_admin::{GroupClosure, GroupClosureReader};
    use nessa_auth::application::ports::AccessError;
    use nessa_auth::domain::OwnerRef;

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

    let chat = conversation("org", "pe_colleague", false);
    let policy = policy()
        .with_groups(std::sync::Arc::new(PanelForOwner))
        .with_shares(std::sync::Arc::new(Rows(Ok(vec![row(
            OwnerRef::Person(principal("pe_owner")),
            ShareRole::Use,
            None,
        )]))))
        .with_billings(std::sync::Arc::new(Billed(true)));

    for action in [
        AccessAction::Read,
        AccessAction::Comment,
        AccessAction::Drive,
    ] {
        assert!(
            allowed(&person(
                &policy,
                action,
                &chat,
                "org",
                "surface:nessa-panel"
            )),
            "{action:?}"
        );
        assert!(
            !allowed(&person(&policy, action, &chat, "org", "pe_stranger")),
            "{action:?}"
        );
    }
}

/// A turn a share started calls Nessa's own turn tools on its person's
/// share (`share.turn_tools`), never on the name the chat was opened in: a
/// use share on an API key lets it, a read share, a subscription or an owner
/// turn's flag does not, and the tools only an owner's turn may call stay so.
#[test]
fn a_shared_turns_tools_are_decided_by_its_persons_share() {
    let chat = conversation("org", "boss", false);
    let shared = |role, api_key| {
        policy()
            .with_groups(std::sync::Arc::new(KaiInTeam(false)))
            .with_shares(std::sync::Arc::new(Rows(Ok(vec![row(
                nessa_auth::domain::OwnerRef::Person(principal("kai")),
                role,
                None,
            )]))))
            .with_billings(std::sync::Arc::new(Billed(api_key)))
    };
    let (org, kai) = (organization("org"), principal("kai"));
    let calls = |policy: &CedarConversationAccessPolicy, action, owner_initiated| {
        allowed(&policy.evaluate(&AccessAsk {
            subject: AccessSubject::AgentTurn {
                organization: &org,
                principal: &kai,
                owner_initiated,
                conversation: "turn-chat",
                is_helper: false,
            },
            action,
            resource: AccessResource::of(&chat),
            held: None,
            request: RequestShape::default(),
            target: None,
        }))
    };
    for action in [
        AccessAction::ReadTurns,
        AccessAction::AskOwner,
        AccessAction::PublishFile,
        AccessAction::ChangesRead,
        AccessAction::ChangesGuideWrite,
        AccessAction::PlanWrite,
        AccessAction::Post,
        AccessAction::ProjectRulesRead,
    ] {
        assert!(
            calls(&shared(ShareRole::Use, true), action, false),
            "{action:?}"
        );
        assert!(
            !calls(&shared(ShareRole::Use, false), action, false),
            "{action:?}"
        );
        assert!(
            !calls(&shared(ShareRole::Comment, true), action, false),
            "{action:?}"
        );
        assert!(
            !calls(&shared(ShareRole::Use, true), action, true),
            "{action:?}"
        );
    }
    for action in [
        AccessAction::AgentTools,
        AccessAction::RequestAccess,
        AccessAction::AppRecordsRead,
        AccessAction::AppRecordsChange,
        AccessAction::AppMachinesRead,
        AccessAction::AppMachinesUse,
        AccessAction::WorkflowsRead,
        AccessAction::WorkflowsChange,
    ] {
        assert!(
            !calls(&shared(ShareRole::Use, true), action, false),
            "{action:?}"
        );
    }
}

#[test]
fn sandbox_egress_admits_a_default_or_connector_host_of_the_conversations_organization() {
    use crate::application::{EgressAsk, SandboxEgressPolicyEvaluator};
    use nessa_auth::domain::{GroupId, Owner, OwnerRef};
    let policy = policy();
    let owners = [
        Owner::person(organization("org"), principal("owner")),
        Owner::new(
            organization("org"),
            OwnerRef::Group(GroupId::new("team").unwrap()),
        ),
        Owner::person(organization("elsewhere"), principal("owner")),
    ];
    for owner in &owners {
        for leader in ["org", "elsewhere"] {
            for origin in ["default", "connector", "admin", ""] {
                for deleted in [false, true] {
                    let leader = organization(leader);
                    let decision = policy.evaluate_egress(&EgressAsk {
                        organization: &leader,
                        owner,
                        app_namespace: &nessa_auth::domain::AppNamespace::DEFAULT,
                        deleted,
                        host: "github.com",
                        port: 443,
                        origin,
                    });
                    let expected = owner.organization() == &leader
                        && !deleted
                        && matches!(origin, "default" | "connector");
                    assert_eq!(
                        allowed(&decision),
                        expected,
                        "{owner:?} {leader:?} {origin} {deleted}"
                    );
                    if expected {
                        assert_eq!(
                            allowed_by(&decision),
                            Some(&["sandbox.egress".to_owned()][..])
                        );
                    } else {
                        assert!(matches!(
                            decision,
                            AccessDecision::Deny(AccessDenial::NotPermitted)
                        ));
                    }
                }
            }
        }
    }
}

#[path = "profiles_policy.rs"]
mod profiles_policy;

#[path = "shares_policy.rs"]
mod shares_policy;

#[path = "sandboxes_policy.rs"]
mod sandboxes_policy;

#[test]
fn spec_dset_007_a_return_is_settled_only_from_the_pill() {
    use crate::application::{AutoPickFact, SettleFact};
    use nessa_session_view::view::SettleKind;
    let policy = policy();
    let access = OwnerAccess::new(&policy);
    let record = conversation("org", "owner", false);
    let caller = crate::application::ConversationCaller {
        organization_id: organization("org"),
        principal_id: principal("owner"),
        surface_id: "decisions".into(),
        action_id: "return".into(),
        person: None,
    };
    let due = AutoPickFact {
        agent_allowed: true,
        recommended_easy: true,
        access: false,
        setting_on: true,
        paused: false,
        now_ms: 400_000,
        due_ms: Some(310_000),
    };
    let settles = |actor: DecisionActor, kind: SettleKind| {
        let auto_pick = (actor == DecisionActor::AutoPick).then_some(due);
        let voice =
            (actor == DecisionActor::Voice).then_some(crate::application::VoiceSettleFact {
                grant_live: true,
                choice_easy: true,
                own_words: false,
                access: false,
            });
        access
            .may_settle(
                &record,
                None,
                &caller,
                SettleFact {
                    actor,
                    kind,
                    ask_kind: nessa_session_view::view::OwnerAskKind::Decision,
                    stale_rule_basis: false,
                    still_screening: false,
                    helper: None,
                    auto_pick,
                    voice,
                },
            )
            .unwrap()
            .is_some()
    };
    for actor in DecisionActor::ALL {
        assert_eq!(
            settles(actor, SettleKind::Decided),
            actor != DecisionActor::Helper,
            "{actor:?}"
        );
        assert_eq!(
            settles(actor, SettleKind::Returned),
            actor == DecisionActor::Pill,
            "{actor:?}"
        );
    }
}

#[test]
fn spec_dvoice_003_voice_settle_allows_only_live_grant_easy_choice_non_access_decided() {
    use crate::application::{AutoPickFact, SettleFact, VoiceSettleFact};
    use nessa_session_view::view::SettleKind;
    let policy = policy();
    let access = OwnerAccess::new(&policy);
    let record = conversation("org", "owner", false);
    let caller = crate::application::ConversationCaller {
        organization_id: organization("org"),
        principal_id: principal("owner"),
        surface_id: "desktop".into(),
        action_id: "voice".into(),
        person: None,
    };
    let due = AutoPickFact {
        agent_allowed: true,
        recommended_easy: true,
        access: false,
        setting_on: true,
        paused: false,
        now_ms: 400_000,
        due_ms: Some(310_000),
    };
    for actor in DecisionActor::ALL {
        for kind in [SettleKind::Decided, SettleKind::Returned] {
            for grant_live in [false, true] {
                for choice_easy in [false, true] {
                    for own_words in [false, true] {
                        for access_ask in [false, true] {
                            let fact = SettleFact {
                                actor,
                                kind,
                                ask_kind: nessa_session_view::view::OwnerAskKind::Decision,
                                stale_rule_basis: false,
                                still_screening: false,
                                helper: None,
                                auto_pick: (actor == DecisionActor::AutoPick).then_some(due),
                                voice: (actor == DecisionActor::Voice).then_some(VoiceSettleFact {
                                    grant_live,
                                    choice_easy,
                                    own_words,
                                    access: access_ask,
                                }),
                            };
                            let allowed = access
                                .may_settle(&record, None, &caller, fact)
                                .unwrap()
                                .is_some();
                            let expected = match (actor, kind) {
                                (DecisionActor::Helper, _) => false,
                                (DecisionActor::Voice, SettleKind::Decided) => {
                                    grant_live && choice_easy && !own_words && !access_ask
                                }
                                (_, SettleKind::Returned) => actor == DecisionActor::Pill,
                                (_, SettleKind::Decided) => true,
                            };
                            assert_eq!(
                                allowed, expected,
                                "actor={actor:?} kind={kind:?} grant_live={grant_live} choice_easy={choice_easy} own_words={own_words} access={access_ask}"
                            );
                        }
                    }
                }
            }
        }
    }
    assert!(access
        .may_settle(
            &record,
            None,
            &caller,
            SettleFact {
                actor: DecisionActor::Voice,
                kind: SettleKind::Decided,
                ask_kind: nessa_session_view::view::OwnerAskKind::Decision,
                stale_rule_basis: false,
                still_screening: false,
                helper: None,
                auto_pick: None,
                voice: None,
            },
        )
        .unwrap()
        .is_none());
}

#[test]
fn spec_dset_002_auto_pick_settles_only_when_due_allowed_and_easy() {
    use crate::application::{AutoPickFact, SettleFact};
    let policy = policy();
    let access = OwnerAccess::new(&policy);
    let record = conversation("org", "owner", false);
    let caller = crate::application::ConversationCaller {
        organization_id: organization("org"),
        principal_id: principal("owner"),
        surface_id: "auto-pick".into(),
        action_id: "pick".into(),
        person: None,
    };
    let due = AutoPickFact {
        agent_allowed: true,
        recommended_easy: true,
        access: false,
        setting_on: true,
        paused: false,
        now_ms: 400_000,
        due_ms: Some(310_000),
    };
    let settles = |actor: DecisionActor, auto_pick: Option<AutoPickFact>| {
        let voice =
            (actor == DecisionActor::Voice).then_some(crate::application::VoiceSettleFact {
                grant_live: true,
                choice_easy: true,
                own_words: false,
                access: false,
            });
        access
            .may_settle(
                &record,
                None,
                &caller,
                SettleFact {
                    actor,
                    kind: nessa_session_view::view::SettleKind::Decided,
                    ask_kind: nessa_session_view::view::OwnerAskKind::Decision,
                    stale_rule_basis: false,
                    still_screening: false,
                    helper: None,
                    auto_pick,
                    voice,
                },
            )
            .unwrap()
            .is_some()
    };
    assert!(settles(DecisionActor::AutoPick, Some(due)));
    assert!(settles(
        DecisionActor::AutoPick,
        Some(AutoPickFact {
            now_ms: 310_000,
            ..due
        })
    ));
    assert!(!settles(
        DecisionActor::AutoPick,
        Some(AutoPickFact {
            now_ms: 309_999,
            ..due
        })
    ));
    assert!(!settles(
        DecisionActor::AutoPick,
        Some(AutoPickFact {
            due_ms: None,
            ..due
        })
    ));
    for refused in [
        AutoPickFact {
            recommended_easy: false,
            ..due
        },
        AutoPickFact {
            agent_allowed: false,
            ..due
        },
        AutoPickFact {
            access: true,
            ..due
        },
        AutoPickFact {
            setting_on: false,
            ..due
        },
        AutoPickFact {
            paused: true,
            ..due
        },
    ] {
        assert!(
            !settles(DecisionActor::AutoPick, Some(refused)),
            "{refused:?}"
        );
    }
    assert!(!settles(DecisionActor::AutoPick, None));
    for actor in DecisionActor::ALL
        .into_iter()
        .filter(|actor| *actor != DecisionActor::AutoPick && *actor != DecisionActor::Helper)
    {
        assert!(settles(actor, None), "{actor:?}");
        assert!(
            settles(
                actor,
                Some(AutoPickFact {
                    paused: true,
                    ..due
                })
            ),
            "{actor:?}"
        );
    }
}

#[test]
fn spec_dset_010_explain_cedar_policy_matrix() {
    use crate::application::{ExplainFact, EXPLAIN_WINDOW_MS};
    let policy = policy();
    let access = OwnerAccess::new(&policy);
    for deleted in [false, true] {
        let record = conversation("org", "owner", deleted);
        for caller_org in ["org", "other-org"] {
            for caller_id in ["owner", "other"] {
                let caller = crate::application::ConversationCaller {
                    organization_id: organization(caller_org),
                    principal_id: principal(caller_id),
                    surface_id: "desktop".into(),
                    action_id: "explain".into(),
                    person: None,
                };
                for settled in [false, true] {
                    for settler in [None, Some("owner"), Some("other")] {
                        for elapsed in [0_u64, EXPLAIN_WINDOW_MS, EXPLAIN_WINDOW_MS + 1] {
                            let settled_at_ms = settled.then_some(1_000_000_u64);
                            let now_ms = 1_000_000_u64 + elapsed;
                            let allowed = access
                                .may_explain(
                                    &record,
                                    &caller,
                                    ExplainFact {
                                        settled,
                                        settler,
                                        settled_at_ms,
                                        now_ms,
                                        window_ms: EXPLAIN_WINDOW_MS,
                                    },
                                )
                                .unwrap();
                            let expected = caller_org == "org"
                                && settled
                                && settler == Some(caller_id)
                                && elapsed <= EXPLAIN_WINDOW_MS;
                            assert_eq!(
                                allowed, expected,
                                "deleted={deleted} caller_org={caller_org} caller_id={caller_id} settled={settled} settler={settler:?} elapsed={elapsed}"
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn spec_prul_002_rule_change_cedar_matrix() {
    use crate::application::{RuleChangeActor, RuleChangeFact, RuleChangeOp};
    use nessa_auth::application::group_admin::{GroupClosure, GroupClosureReader};
    use nessa_auth::application::ports::AccessError;
    use nessa_auth::domain::{AppNamespace, GroupId, Owner, OwnerRef};

    struct OnlyMemberInTeam(PrincipalId, GroupId);
    impl GroupClosureReader for OnlyMemberInTeam {
        fn closure(
            &self,
            _: &OrganizationId,
            principal: &PrincipalId,
        ) -> Result<GroupClosure, AccessError> {
            let groups = if principal == &self.0 {
                vec![self.1.clone()]
            } else {
                Vec::new()
            };
            Ok(GroupClosure {
                revision: 1,
                groups,
                stands_for: None,
            })
        }
    }

    let org = organization("org");
    let foreign_org = organization("other");
    let owner = principal("owner");
    let member = principal("kai");
    let outsider = principal("outsider");
    let app = principal("app-notes");
    let team = GroupId::new("team").unwrap();

    let policy = policy().with_groups(std::sync::Arc::new(OnlyMemberInTeam(
        member.clone(),
        team.clone(),
    )));
    let access = OwnerAccess::new(&policy);

    let personal_owner = Owner::person(org.clone(), owner.clone());
    let group_owner = Owner::new(org.clone(), OwnerRef::Group(team));

    for op in RuleChangeOp::ALL {
        for actor in [
            RuleChangeActor::Person,
            RuleChangeActor::Helper,
            RuleChangeActor::Agent,
        ] {
            let fact = RuleChangeFact {
                actor,
                operation: op,
            };

            let person_on_own = access
                .may_change_rule(
                    &personal_owner,
                    None,
                    None,
                    AccessSubject::Person {
                        organization: &org,
                        principal: &owner,
                        app_namespace: &AppNamespace::DEFAULT,
                    },
                    fact,
                )
                .unwrap();
            assert_eq!(
                person_on_own,
                actor == RuleChangeActor::Person,
                "[PRUL-002|cedar|cedar-rule-change-matrix] person on own actor={actor:?} op={op:?}"
            );

            let owner_on_app_channel = access
                .may_change_rule(
                    &personal_owner,
                    None,
                    Some(&app),
                    AccessSubject::Person {
                        organization: &org,
                        principal: &owner,
                        app_namespace: &AppNamespace::DEFAULT,
                    },
                    fact,
                )
                .unwrap();
            assert_eq!(
                owner_on_app_channel,
                actor == RuleChangeActor::Person,
                "[PRUL-002|cedar|cedar-rule-change-matrix] owner on made_for channel actor={actor:?} op={op:?}"
            );

            let app_on_own_made_for_channel = access
                .may_change_rule(
                    &personal_owner,
                    None,
                    Some(&app),
                    AccessSubject::Person {
                        organization: &org,
                        principal: &app,
                        app_namespace: &AppNamespace::DEFAULT,
                    },
                    fact,
                )
                .unwrap();
            assert!(
                !app_on_own_made_for_channel,
                "[PRUL-002|cedar|cedar-rule-change-matrix] made_for app denied rule change actor={actor:?} op={op:?}"
            );

            let member_on_group = access
                .may_change_rule(
                    &group_owner,
                    None,
                    None,
                    AccessSubject::Person {
                        organization: &org,
                        principal: &member,
                        app_namespace: &AppNamespace::DEFAULT,
                    },
                    fact,
                )
                .unwrap();
            assert_eq!(
                member_on_group,
                actor == RuleChangeActor::Person,
                "[PRUL-002|cedar|cedar-rule-change-matrix] group member actor={actor:?} op={op:?}"
            );

            let outsider_on_group = access
                .may_change_rule(
                    &group_owner,
                    None,
                    None,
                    AccessSubject::Person {
                        organization: &org,
                        principal: &outsider,
                        app_namespace: &AppNamespace::DEFAULT,
                    },
                    fact,
                )
                .unwrap();
            assert!(
                !outsider_on_group,
                "[PRUL-002|cedar|cedar-rule-change-matrix] outsider denied actor={actor:?} op={op:?}"
            );

            let foreign_on_own = access
                .may_change_rule(
                    &personal_owner,
                    None,
                    None,
                    AccessSubject::Person {
                        organization: &foreign_org,
                        principal: &owner,
                        app_namespace: &AppNamespace::DEFAULT,
                    },
                    fact,
                )
                .unwrap();
            assert!(
                !foreign_on_own,
                "[PRUL-002|cedar|cedar-rule-change-matrix] foreign org denied actor={actor:?} op={op:?}"
            );

            let agent_turn_on_own = access
                .may_change_rule(
                    &personal_owner,
                    None,
                    None,
                    AccessSubject::AgentTurn {
                        organization: &org,
                        principal: &owner,
                        owner_initiated: true,
                        conversation: "conv-1",
                        is_helper: true,
                    },
                    fact,
                )
                .unwrap();
            let expected_helper = actor == RuleChangeActor::Helper
                && matches!(op, RuleChangeOp::Propose | RuleChangeOp::AskQuestion);
            assert_eq!(
                agent_turn_on_own, expected_helper,
                "[PRUL-002|cedar|cedar-rule-change-matrix] helper turn actor={actor:?} op={op:?}"
            );
        }
    }

    let missing_context = policy.evaluate(&AccessAsk {
        subject: AccessSubject::Person {
            organization: &org,
            principal: &owner,
            app_namespace: &AppNamespace::DEFAULT,
        },
        action: AccessAction::RuleChange,
        resource: AccessResource::Channel {
            id: None,
            owner: &personal_owner,
            made_for: None,
        },
        held: None,
        request: RequestShape::default(),
        target: None,
    });
    assert!(
        matches!(missing_context, AccessDecision::Deny(_)),
        "[PRUL-002|cedar|cedar-rule-change-matrix] missing ruleChange context denied"
    );
}

#[test]
fn spec_prul_006_settle_cedar_rule_question_and_stale_basis() {
    use crate::application::{AutoPickFact, SettleFact, VoiceSettleFact};
    use nessa_session_view::view::{OwnerAskKind, SettleKind};
    let policy = policy();
    let access = OwnerAccess::new(&policy);
    let record = conversation("org", "owner", false);
    let caller = crate::application::ConversationCaller {
        organization_id: organization("org"),
        principal_id: principal("owner"),
        surface_id: "desktop".into(),
        action_id: "settle".into(),
        person: None,
    };
    let due = AutoPickFact {
        agent_allowed: true,
        recommended_easy: true,
        access: false,
        setting_on: true,
        paused: false,
        now_ms: 400_000,
        due_ms: Some(310_000),
    };
    let live_voice = VoiceSettleFact {
        grant_live: true,
        choice_easy: true,
        own_words: false,
        access: false,
    };

    for actor in DecisionActor::ALL {
        for ask_kind in [OwnerAskKind::Decision, OwnerAskKind::Rule] {
            for stale_rule_basis in [false, true] {
                let fact = SettleFact {
                    actor,
                    kind: SettleKind::Decided,
                    ask_kind,
                    stale_rule_basis,
                    still_screening: false,
                    auto_pick: (actor == DecisionActor::AutoPick).then_some(due),
                    voice: (actor == DecisionActor::Voice).then_some(live_voice),
                    helper: None,
                };
                let allowed = access
                    .may_settle(&record, None, &caller, fact)
                    .unwrap()
                    .is_some();
                let is_person = matches!(
                    actor,
                    DecisionActor::Chat | DecisionActor::Pill | DecisionActor::Voice
                );
                let expected = if actor == DecisionActor::Helper {
                    false
                } else if ask_kind == OwnerAskKind::Rule {
                    is_person
                } else {
                    !(stale_rule_basis && actor == DecisionActor::AutoPick)
                };
                assert_eq!(
                    allowed, expected,
                    "[PRUL-006|cedar|rule-question-person-only] actor={actor:?} ask_kind={ask_kind:?} stale_rule_basis={stale_rule_basis}"
                );
            }
        }
    }
}

#[test]
fn spec_dhlp_012_only_the_person_asked_sends_a_change() {
    let policy = policy();
    let access = OwnerAccess::new(&policy);
    let record = conversation("org-1", "person-1", false);
    let caller = |who: &str| crate::application::ConversationCaller {
        organization_id: organization("org-1"),
        principal_id: principal(who),
        surface_id: "desktop".into(),
        action_id: "change".into(),
        person: None,
    };
    let owner = Initiator::Owner;
    let shared = Initiator::Shared(SharedInitiator::new("person-2").unwrap());
    let grant = Initiator::Grant(GrantInitiator::new("phone", 1).unwrap());
    let agent = Initiator::Agent(
        AgentSource::new(record.id().to_string(), ExecutionId::new("source").unwrap()).unwrap(),
    );
    for (who, asked_of, initiator, allowed) in [
        ("person-1", None, &owner, true),
        ("person-2", Some("person-2"), &shared, true),
        ("person-1", Some("person-2"), &owner, false),
        ("person-2", None, &shared, false),
        ("person-1", None, &grant, false),
        ("person-1", None, &agent, false),
    ] {
        assert_eq!(
            access
                .may_follow_up(&record, asked_of, &caller(who), initiator)
                .unwrap(),
            allowed,
            "[DHLP-012|cedar] {who} {asked_of:?} {initiator:?}"
        );
    }
}

#[test]
fn spec_dhlp_001_helper_access_and_tool_isolation() {
    use crate::application::{
        helper_tool_call, HelperSettleFact, RuleChangeActor, RuleChangeFact, RuleChangeOp,
        SettleFact, ToolDecision, ToolInitiator, ToolPolicyEvaluator,
    };
    use crate::domain::{ChannelId, ToolSource};
    use crate::infrastructure::CedarToolPolicyEvaluator;
    use nessa_session_view::view::{OwnerAskKind, SettleKind};
    use nessa_types::agents::AgentId;

    let policy = policy();
    let org = organization("org-1");
    let owner = principal("person-1");
    let caller = crate::application::ConversationCaller {
        organization_id: org.clone(),
        principal_id: owner.clone(),
        surface_id: "desktop".into(),
        action_id: "settle".into(),
        person: None,
    };
    let record = conversation("org-1", "person-1", false);
    let conv_str = record.id().to_string();

    let helper_subject = AccessSubject::AgentTurn {
        organization: &org,
        principal: &owner,
        owner_initiated: true,
        conversation: &conv_str,
        is_helper: true,
    };
    let regular_subject = AccessSubject::AgentTurn {
        organization: &org,
        principal: &owner,
        owner_initiated: true,
        conversation: &conv_str,
        is_helper: false,
    };
    let owner_obj = Owner::person(org.clone(), owner.clone());
    let channel_id = ChannelId::new("ch_aaaaaaaaaa").unwrap();

    for forbidden_action in [
        AccessAction::AskOwner,
        AccessAction::RequestAccess,
        AccessAction::PublishFile,
        AccessAction::StartThread,
        AccessAction::ChangesGuideWrite,
        AccessAction::PlanWrite,
        AccessAction::Post,
        AccessAction::AgentTools,
        AccessAction::CloseCreated,
    ] {
        let decision = policy.evaluate(&AccessAsk {
            subject: helper_subject,
            action: forbidden_action,
            resource: AccessResource::of(&record),
            held: None,
            request: RequestShape::default(),
            target: None,
        });
        assert!(
            matches!(decision, AccessDecision::Deny(_)),
            "[DHLP-001|cedar] helper must be denied {forbidden_action:?}"
        );
    }

    for allowed_conv_action in [
        AccessAction::DecisionScreen,
        AccessAction::HelperContextRead,
        AccessAction::ReadTurns,
        AccessAction::ChangesRead,
        AccessAction::ProjectRulesRead,
    ] {
        let decision = policy.evaluate(&AccessAsk {
            subject: helper_subject,
            action: allowed_conv_action,
            resource: AccessResource::of(&record),
            held: None,
            request: RequestShape::default(),
            target: None,
        });
        assert!(
            matches!(decision, AccessDecision::Allow { .. }),
            "[DHLP-001|cedar] helper must be allowed {allowed_conv_action:?}"
        );
    }

    for helper_only_action in [
        AccessAction::DecisionScreen,
        AccessAction::HelperContextRead,
    ] {
        let decision = policy.evaluate(&AccessAsk {
            subject: regular_subject,
            action: helper_only_action,
            resource: AccessResource::of(&record),
            held: None,
            request: RequestShape::default(),
            target: None,
        });
        assert!(
            matches!(decision, AccessDecision::Deny(_)),
            "[DHLP-001|cedar] non-helper agent must be denied {helper_only_action:?}"
        );
    }

    let helper_propose = policy.evaluate(&AccessAsk {
        subject: helper_subject,
        action: AccessAction::RuleChange,
        resource: AccessResource::Channel {
            owner: &owner_obj,
            id: Some(&channel_id),
            made_for: None,
        },
        held: None,
        request: RequestShape {
            rule_change: Some(RuleChangeFact {
                actor: RuleChangeActor::Helper,
                operation: RuleChangeOp::Propose,
            }),
            ..RequestShape::default()
        },
        target: None,
    });
    assert!(matches!(helper_propose, AccessDecision::Allow { .. }));

    let regular_impersonating_helper = policy.evaluate(&AccessAsk {
        subject: regular_subject,
        action: AccessAction::RuleChange,
        resource: AccessResource::Channel {
            owner: &owner_obj,
            id: Some(&channel_id),
            made_for: None,
        },
        held: None,
        request: RequestShape {
            rule_change: Some(RuleChangeFact {
                actor: RuleChangeActor::Helper,
                operation: RuleChangeOp::Propose,
            }),
            ..RequestShape::default()
        },
        target: None,
    });
    assert!(matches!(
        regular_impersonating_helper,
        AccessDecision::Deny(_)
    ));

    let helper_confirm_forbidden = policy.evaluate(&AccessAsk {
        subject: helper_subject,
        action: AccessAction::RuleChange,
        resource: AccessResource::Channel {
            owner: &owner_obj,
            id: Some(&channel_id),
            made_for: None,
        },
        held: None,
        request: RequestShape {
            rule_change: Some(RuleChangeFact {
                actor: RuleChangeActor::Helper,
                operation: RuleChangeOp::Confirm,
            }),
            ..RequestShape::default()
        },
        target: None,
    });
    assert!(matches!(helper_confirm_forbidden, AccessDecision::Deny(_)));

    let access = OwnerAccess::new(&policy);
    let screening_voice = SettleFact {
        actor: DecisionActor::Voice,
        kind: SettleKind::Decided,
        ask_kind: OwnerAskKind::Decision,
        stale_rule_basis: false,
        still_screening: true,
        auto_pick: None,
        voice: Some(crate::application::VoiceSettleFact {
            grant_live: true,
            choice_easy: true,
            own_words: false,
            access: false,
        }),
        helper: None,
    };
    assert!(access
        .may_settle(&record, None, &caller, screening_voice)
        .unwrap()
        .is_none());

    let screening_auto_pick = SettleFact {
        actor: DecisionActor::AutoPick,
        voice: None,
        auto_pick: Some(crate::application::AutoPickFact {
            agent_allowed: true,
            recommended_easy: true,
            access: false,
            setting_on: true,
            paused: false,
            now_ms: 400_000,
            due_ms: Some(310_000),
        }),
        ..screening_voice
    };
    assert!(access
        .may_settle(&record, None, &caller, screening_auto_pick)
        .unwrap()
        .is_none());

    let screening_chat = SettleFact {
        actor: DecisionActor::Chat,
        voice: None,
        auto_pick: None,
        ..screening_voice
    };
    assert!(access
        .may_settle(&record, None, &caller, screening_chat)
        .unwrap()
        .is_some());

    let screening_pill = SettleFact {
        actor: DecisionActor::Pill,
        ..screening_chat
    };
    assert!(access
        .may_settle(&record, None, &caller, screening_pill)
        .unwrap()
        .is_none());

    let helper_return_allowed = SettleFact {
        actor: DecisionActor::Helper,
        kind: SettleKind::Returned,
        ask_kind: OwnerAskKind::Decision,
        stale_rule_basis: false,
        still_screening: true,
        auto_pick: None,
        voice: None,
        helper: Some(HelperSettleFact {
            send_back_on: true,
            answer_on: false,
            choice_easy: false,
            access: false,
        }),
    };
    assert!(access
        .may_settle(&record, None, &caller, helper_return_allowed)
        .unwrap()
        .is_some());

    let helper_return_off = SettleFact {
        helper: Some(HelperSettleFact {
            send_back_on: false,
            answer_on: false,
            choice_easy: false,
            access: false,
        }),
        ..helper_return_allowed
    };
    assert!(access
        .may_settle(&record, None, &caller, helper_return_off)
        .unwrap()
        .is_none());

    let helper_return_access = SettleFact {
        helper: Some(HelperSettleFact {
            send_back_on: true,
            answer_on: false,
            choice_easy: false,
            access: true,
        }),
        ..helper_return_allowed
    };
    assert!(access
        .may_settle(&record, None, &caller, helper_return_access)
        .unwrap()
        .is_none());

    let helper_return_after_shown = SettleFact {
        still_screening: false,
        ..helper_return_allowed
    };
    assert!(access
        .may_settle(&record, None, &caller, helper_return_after_shown)
        .unwrap()
        .is_none());

    let answer = SettleFact {
        kind: SettleKind::Decided,
        helper: Some(HelperSettleFact {
            send_back_on: false,
            answer_on: true,
            choice_easy: true,
            access: false,
        }),
        ..helper_return_allowed
    };
    let settles = |fact: SettleFact| {
        access
            .may_settle(&record, None, &caller, fact)
            .unwrap()
            .is_some()
    };
    let with = |helper: HelperSettleFact| SettleFact {
        helper: Some(helper),
        ..answer
    };
    let easy = answer.helper.unwrap();
    assert!(settles(answer));
    for (refused, why) in [
        (
            with(HelperSettleFact {
                answer_on: false,
                ..easy
            }),
            "answering is off",
        ),
        (
            with(HelperSettleFact {
                choice_easy: false,
                ..easy
            }),
            "the choice is costly",
        ),
        (
            with(HelperSettleFact {
                access: true,
                ..easy
            }),
            "an access question",
        ),
        (
            SettleFact {
                helper: None,
                ..answer
            },
            "no helper facts",
        ),
        (
            SettleFact {
                still_screening: false,
                ..answer
            },
            "already shown",
        ),
        (
            SettleFact {
                ask_kind: OwnerAskKind::Rule,
                ..answer
            },
            "a rule question",
        ),
        (
            SettleFact {
                stale_rule_basis: true,
                ..answer
            },
            "a stale rule",
        ),
    ] {
        assert!(!settles(refused), "[DHLP-011|cedar] {why}");
    }

    let tool_policy = CedarToolPolicyEvaluator::new().expect("tool policy");
    let claude = ToolSource::Agent(AgentId::parse("claude").unwrap());
    let codex = ToolSource::Agent(AgentId::parse("codex").unwrap());
    for (src, name) in [
        (claude, "Read"),
        (claude, "Glob"),
        (claude, "Grep"),
        (claude, "LS"),
        (claude, "ToolSearch"),
        (codex, "read"),
        (claude, "mcp__nessa-agents__decision_screen"),
        (claude, "mcp__nessa-agents__helper_read_project_context"),
        (claude, "mcp__nessa-agents__helper_notes_edit"),
        (claude, "mcp__nessa-agents__helper_propose_rule"),
        (codex, "nessa-agents/decision_screen"),
    ] {
        let decision = tool_policy
            .evaluate(ToolInitiator::Helper, helper_tool_call(src, name))
            .expect("evaluate");
        assert!(
            matches!(decision, ToolDecision::Allow { .. }),
            "[DHLP-003|tool-cedar] helper must be allowed {name}"
        );
    }
    for (src, name) in [
        (claude, "Bash"),
        (claude, "Edit"),
        (claude, "Write"),
        (claude, "WebFetch"),
        (claude, "Agent"),
        (codex, "shell"),
        (codex, "write"),
        (claude, "mcp__nessa-agents__ask_owner"),
        (claude, "mcp__nessa-agents__start_thread"),
        (claude, "mcp__nessa-agents__publish_file"),
        (claude, "mcp__nessa-agents__request_access"),
        (claude, "mcp__other__anything"),
    ] {
        let decision = tool_policy
            .evaluate(ToolInitiator::Helper, helper_tool_call(src, name))
            .expect("evaluate");
        assert!(
            matches!(decision, ToolDecision::Refuse { .. }),
            "[DHLP-003|tool-cedar] helper must be refused {name}"
        );
    }
}

#[test]
fn spec_artstore_011_only_the_owner_in_its_app_reads_and_edits_an_artifact() {
    use nessa_auth::domain::{AppNamespace, GroupId, Owner, OwnerRef};
    let policy = policy().with_groups(std::sync::Arc::new(Closures));
    let home = organization("org");
    let elsewhere = organization("elsewhere");
    let person = |who: &str| Owner::person(home.clone(), principal(who));
    let team = Owner::new(home.clone(), OwnerRef::Group(GroupId::new("team").unwrap()));
    let (nessa, notes) = (
        AppNamespace::DEFAULT,
        AppNamespace::extension("notes").unwrap(),
    );
    for (action, id) in [
        (AccessAction::ArtifactRead, "owner.own_artifact_read"),
        (AccessAction::ArtifactEdit, "owner.artifact_edit"),
        (AccessAction::ArtifactArrange, "owner.artifact_edit"),
        (AccessAction::LibraryRead, "owner.library"),
        (AccessAction::LibraryEdit, "owner.library"),
    ] {
        fn resource<'a>(
            action: AccessAction,
            owner: &'a Owner,
            app_namespace: &'a AppNamespace,
        ) -> AccessResource<'a> {
            match action {
                AccessAction::LibraryRead | AccessAction::LibraryEdit => AccessResource::Library {
                    owner,
                    app_namespace,
                },
                _ => AccessResource::Artifact {
                    owner,
                    app_namespace,
                },
            }
        }
        let ask = |organization, who: &str, through, owner: &Owner, app| {
            policy.evaluate(&AccessAsk {
                subject: AccessSubject::Person {
                    organization,
                    principal: &principal(who),
                    app_namespace: through,
                },
                action,
                resource: resource(action, owner, app),
                held: None,
                request: RequestShape::default(),
                target: None,
            })
        };
        let permitted = Some(&[id.to_owned()][..]);
        let mine = person("owner");
        assert_eq!(
            allowed_by(&ask(&home, "owner", &nessa, &mine, &nessa)),
            permitted
        );
        assert_eq!(
            allowed_by(&ask(&home, "owner", &notes, &mine, &notes)),
            permitted
        );
        assert_eq!(
            allowed_by(&ask(&home, "owner", &nessa, &team, &nessa)),
            permitted
        );
        for (organization, who, through, owner, app) in [
            (&home, "kai", &nessa, &mine, &nessa),
            (&home, "kai", &nessa, &team, &nessa),
            (&elsewhere, "owner", &nessa, &mine, &nessa),
            (&home, "owner", &notes, &mine, &nessa),
            (&home, "owner", &nessa, &mine, &notes),
        ] {
            assert!(!allowed(&ask(organization, who, through, owner, app)));
        }
        assert!(matches!(
            ask(&home, "broken", &nessa, &team, &nessa),
            AccessDecision::Deny(AccessDenial::Unavailable)
        ));
        assert!(!allowed(&paired(
            &policy,
            action,
            resource(action, &mine, &nessa),
            &Paired::default()
        )));
    }
}

#[test]
fn spec_review_010_a_folder_choice_is_never_easy_for_the_voice_or_the_helper() {
    let ask = |picks: Option<&str>| {
        let mut choice = serde_json::json!({
            "label": "Choose a folder", "consequence": "I start there.", "undo": "easy",
        });
        if let Some(picks) = picks {
            choice["picks"] = picks.into();
        }
        serde_json::from_value::<nessa_session_view::view::OwnerAsk>(serde_json::json!({
            "askId": "0123456789abcdef0123456789abcdef",
            "question": "Where is the code?",
            "choices": [choice, {"label": "Nothing", "consequence": "I write it here."}],
            "recommended": 0,
            "reason": "It is there already.",
            "askedAtMs": 5,
        }))
        .unwrap()
    };
    let easy = |picks| {
        let answer = "Choose a folder. /home/ada/code on my computer";
        crate::application::VoiceSettleFact::of(&ask(picks), answer, true).choice_easy
    };
    assert!(easy(None));
    assert!(!easy(Some("folder")));
}
