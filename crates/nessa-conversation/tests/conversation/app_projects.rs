use super::*;
use crate::application::{
    AccessAction, AccessAsk, AccessDecision, AccessResource, AccessSubject,
    ConversationAccessPolicyEvaluator,
};

const EVERY_RIGHT: [PluginRight; 4] = [
    PluginRight::ProjectsRead,
    PluginRight::ProjectsChange,
    PluginRight::ProjectsReadEverywhere,
    PluginRight::ProjectsChangeEverywhere,
];

fn admitted(right: PluginRight, action: AccessAction, resource: AccessResource<'_>) -> bool {
    let policy = policy(&Arc::new(Credentials(Mutex::new(Credential::Live(
        AppRights::new(right, &[]),
    )))));
    let app = caller(APP, "ask");
    matches!(
        policy.evaluate(&AccessAsk {
            subject: AccessSubject::Person {
                organization: &app.organization_id,
                principal: &app.principal_id,
                app_namespace: &nessa_auth_ports::domain::AppNamespace::DEFAULT,
            },
            action,
            resource,
            held: None,
            request: Default::default(),
            target: None,
        }),
        AccessDecision::Allow { .. }
    )
}

fn holders(action: AccessAction, resource: AccessResource<'_>) -> Vec<PluginRight> {
    EVERY_RIGHT
        .into_iter()
        .filter(|right| admitted(*right, action, resource))
        .collect()
}

#[test]
fn spec_appright_012_each_project_action_is_admitted_to_exactly_the_rights_that_cover_it() {
    use PluginRight::{
        ProjectsChange as Change, ProjectsChangeEverywhere as ChangeAll,
        ProjectsReadEverywhere as ReadAll,
    };
    let app = PrincipalId::new(APP).unwrap();
    let other_app = PrincipalId::new("app:person:other").unwrap();
    let person = caller("person", "ask").owner();
    let stranger = caller("someone", "ask").owner();
    let team = Owner::new(
        person.organization().clone(),
        nessa_auth_ports::domain::OwnerRef::Group(
            nessa_auth_ports::domain::GroupId::new("person").unwrap(),
        ),
    );
    let itself = caller(APP, "ask").owner();
    let project = |owner, made_for| AccessResource::Channel {
        id: None,
        owner,
        made_for,
    };
    let every = EVERY_RIGHT.to_vec();
    for (action, own, persons) in [
        (
            AccessAction::ChannelRead,
            every.clone(),
            vec![ReadAll, ChangeAll],
        ),
        (
            AccessAction::ChannelSettings,
            vec![Change, ChangeAll],
            vec![ChangeAll],
        ),
    ] {
        assert_eq!(
            holders(action, project(&person, Some(&app))),
            own,
            "{action:?}"
        );
        assert_eq!(
            holders(action, project(&person, None)),
            persons,
            "{action:?}"
        );
        assert_eq!(
            holders(action, project(&person, Some(&other_app))),
            persons,
            "{action:?}"
        );
        for out_of_reach in [&stranger, &team] {
            assert!(
                holders(action, project(out_of_reach, None)).is_empty(),
                "{action:?}"
            );
        }
    }
    for action in [AccessAction::ChannelRead, AccessAction::ChannelSettings] {
        assert!(
            holders(action, project(&team, Some(&app))).is_empty(),
            "{action:?}: a project moved to a team is the team's"
        );
    }
    let namespace = nessa_auth_ports::domain::AppNamespace::DEFAULT;
    for (action, held) in [
        (AccessAction::ChannelList, vec![ReadAll, ChangeAll]),
        (AccessAction::ChannelCreate, vec![ChangeAll]),
    ] {
        let catalogue = |owner| AccessResource::Catalogue {
            owner,
            app_namespace: &namespace,
        };
        assert_eq!(holders(action, catalogue(&person)), held, "{action:?}");
        for out_of_reach in [&stranger, &team] {
            assert!(
                holders(action, catalogue(out_of_reach)).is_empty(),
                "{action:?}"
            );
        }
    }
    assert!(holders(
        AccessAction::ChannelCreate,
        AccessResource::Catalogue {
            owner: &itself,
            app_namespace: &namespace,
        }
    )
    .is_empty());
    let chat = |owner, made_for, deleted, decision_helper| AccessResource::Conversation {
        id: None,
        owner,
        app_namespace: &namespace,
        deleted,
        created_by: None,
        project_lead: None,
        asked_of: None,
        agent: None,
        made_for,
        full_access: false,
        decision_helper,
    };
    for (action, own, everywhere) in [
        (AccessAction::ChangesRead, every, vec![ReadAll, ChangeAll]),
        (
            AccessAction::ChangesGuideWrite,
            vec![Change, ChangeAll],
            vec![ChangeAll],
        ),
    ] {
        for (chat, held) in [
            (chat(&person, Some(&app), false, false), &own),
            (chat(&itself, Some(&app), false, false), &own),
            (chat(&person, None, false, false), &everywhere),
            (chat(&person, Some(&other_app), false, false), &everywhere),
            (chat(&itself, None, false, false), &everywhere),
        ] {
            assert_eq!(&holders(action, chat), held, "{action:?} {chat:?}");
        }
        for closed in [
            chat(&person, Some(&app), true, false),
            chat(&person, None, true, false),
            chat(&person, None, false, true),
            chat(&stranger, None, false, false),
            chat(&team, None, false, false),
        ] {
            assert!(holders(action, closed).is_empty(), "{action:?}");
        }
    }
}

impl Chats {
    async fn projects(&self) -> crate::application::ChannelListing {
        self.fixture
            .service
            .list_channels(&caller(APP, "projects"))
            .await
            .unwrap()
    }

    async fn persons_project(&self) -> Channel {
        self.fixture
            .service
            .create_channel(
                caller("person", "plain"),
                caller("person", "plain").owner(),
                "plain".into(),
                request(None),
            )
            .await
            .unwrap()
    }

    async fn switches(&self, project: &Channel) -> bool {
        self.fixture
            .service
            .set_channel_switch(
                &caller(APP, "switch"),
                project.id(),
                crate::domain::ChannelSwitch::Coordinator,
                true,
            )
            .await
            .is_ok()
    }

    async fn makes(&self, name: &str) -> Result<Channel, ChannelError> {
        self.fixture
            .service
            .create_channel(
                caller(APP, name),
                caller("person", name).owner(),
                name.into(),
                request(None),
            )
            .await
    }
}

#[tokio::test]
async fn spec_appright_012_an_app_lists_its_own_project_and_with_everywhere_all_of_them() {
    for (right, everywhere) in EVERY_RIGHT.into_iter().zip([false, false, true, true]) {
        let chats = Chats::with(right);
        let own = chats.project_of(APP).await;
        let others = [
            chats.project_of("app:person:other").await,
            chats.persons_project().await,
        ];
        let listing = chats.projects().await;
        let mut listed: Vec<_> = listing
            .channels
            .iter()
            .map(|channel| channel.id().to_string())
            .collect();
        listed.sort();
        let mut expected = vec![own.id().to_string()];
        if everywhere {
            expected.extend(others.iter().map(|channel| channel.id().to_string()));
        }
        expected.sort();
        assert_eq!(listed, expected, "{right:?}");
        assert!(everywhere || listing.places.contains_key(own.id()));
    }
}

#[tokio::test]
async fn spec_appright_012_an_app_changes_its_own_project_and_with_everywhere_any() {
    for (right, changes_own, everywhere) in [
        (PluginRight::ProjectsRead, false, false),
        (PluginRight::ProjectsChange, true, false),
        (PluginRight::ProjectsReadEverywhere, false, false),
        (PluginRight::ProjectsChangeEverywhere, true, true),
    ] {
        let chats = Chats::with(right);
        let own = chats.project_of(APP).await;
        let persons = chats.persons_project().await;
        assert_eq!(chats.switches(&own).await, changes_own, "{right:?}");
        assert_eq!(chats.switches(&persons).await, everywhere, "{right:?}");
        let made = chats.makes("fresh").await;
        assert_eq!(made.is_ok(), everywhere, "{right:?}");
        if let Ok(made) = made {
            assert_eq!(made.owner(), &caller("person", "ask").owner());
            assert_eq!(made.made_for_app(), None);
        }
    }
}

#[tokio::test]
async fn spec_appright_012_an_app_reaches_no_project_once_its_credential_is_gone() {
    let chats = Chats::with(PluginRight::ProjectsChangeEverywhere);
    let persons = chats.persons_project().await;
    chats.now(Credential::Gone);
    assert!(matches!(
        chats
            .fixture
            .service
            .list_channels(&caller(APP, "projects"))
            .await,
        Err(ChannelError::Forbidden)
    ));
    assert!(!chats.switches(&persons).await);
    assert!(chats.makes("late").await.is_err());
}

#[tokio::test]
async fn spec_appright_012_an_app_reads_the_rules_of_its_own_project_and_with_everywhere_any() {
    for (right, everywhere) in EVERY_RIGHT.into_iter().zip([false, false, true, true]) {
        let chats = Chats::with(right);
        let own = chats.project_of(APP).await;
        let persons = chats.persons_project().await;
        for (project, read) in [
            (own.id().to_string(), true),
            (persons.id().to_string(), everywhere),
            (ChannelId::DEFAULT.to_owned(), everywhere),
        ] {
            assert_eq!(
                chats
                    .fixture
                    .service
                    .admits_project_read(&caller(APP, "rules"), &project)
                    .await
                    .unwrap_or(false),
                read,
                "{right:?} {project}"
            );
        }
    }
}

#[tokio::test]
async fn spec_prul_011_an_app_is_told_the_persons_rules_for_all_only_with_a_right_to_everything() {
    use crate::application::{RuleChangeOp, RuleChangeRequest};
    for (right, everywhere) in EVERY_RIGHT.into_iter().zip([0, 0, 1, 1]) {
        let chats = Chats::with(right);
        let own = chats.project_of(APP).await;
        let service = &chats.fixture.service;
        service
            .change_rule(
                caller("person", "rule"),
                RuleChangeRequest {
                    project_id: "all".into(),
                    op: RuleChangeOp::Confirm,
                    rule_id: None,
                    proposal_id: None,
                    base_rev: None,
                    text: Some("Never ship on Fridays".into()),
                    source: None,
                },
            )
            .await
            .unwrap();
        for (by, told) in [
            (caller("person", "read"), 1),
            (caller(APP, "read"), everywhere),
        ] {
            let read = service
                .project_rules(by, own.id().to_string(), None, false, false)
                .await
                .unwrap();
            assert_eq!(read.rules.len(), told, "{right:?}");
        }
    }
}

#[tokio::test]
async fn spec_appright_012_what_an_app_makes_and_copies_is_recorded_as_the_apps() {
    use crate::application::{SettingsChange, SettingsOutcome};
    let chats = Chats::with(PluginRight::ProjectsChangeEverywhere);
    let made = chats.makes("fresh").await.unwrap();
    let _ = chats
        .fixture
        .service
        .pack_channel_folder(&caller(APP, "copy"), made.id())
        .await;
    let records = chats.fixture.settings.records.lock().unwrap().clone();
    let mut operations: Vec<_> = records
        .iter()
        .map(|record| record.operation_id.clone())
        .collect();
    operations.dedup();
    assert_eq!((records.len(), operations.len()), (4, 2));
    for record in &records {
        assert_eq!(record.caller.principal_id.as_str(), APP);
    }
    assert_eq!(
        records[0].change,
        SettingsChange::ChannelMade {
            channel: made.id().clone(),
            name: "design-review".into(),
            folder: made.folder().path.clone(),
        }
    );
    assert!(matches!(
        records[1].outcome,
        SettingsOutcome::Applied { changed: true, .. }
    ));
    assert_eq!(
        records[2].change,
        SettingsChange::ChannelFolderCopied {
            channel: made.id().clone(),
        }
    );
    chats.persons_project().await;
    assert_eq!(chats.fixture.settings.records.lock().unwrap().len(), 4);
}

#[tokio::test]
async fn spec_appright_012_a_project_an_app_cannot_record_is_not_made() {
    let chats = Chats::with(PluginRight::ProjectsChangeEverywhere);
    let before = chats.projects().await.channels.len();
    chats
        .fixture
        .settings
        .failing
        .store(true, std::sync::atomic::Ordering::SeqCst);
    assert!(chats.makes("fresh").await.is_err());
    assert_eq!(chats.projects().await.channels.len(), before);
}

#[tokio::test]
async fn spec_appright_012_an_apps_request_is_never_taken_for_its_persons() {
    let chats = Chats::with(PluginRight::ProjectsChangeEverywhere);
    let persons = chats.persons_project().await;
    let made = chats.makes("plain").await.unwrap();
    assert_ne!(made.id(), persons.id());
    assert_eq!(chats.makes("plain").await.unwrap().id(), made.id());
}

#[test]
fn spec_appright_013_everything_is_every_right_and_no_more() {
    let everything = PluginRight::Everything;
    let person = caller("person", "ask").owner();
    let namespace = nessa_auth_ports::domain::AppNamespace::DEFAULT;
    let catalogue = AccessResource::Catalogue {
        owner: &person,
        app_namespace: &namespace,
    };
    let project = AccessResource::Channel {
        id: None,
        owner: &person,
        made_for: None,
    };
    let chat = |decision_helper| AccessResource::Conversation {
        id: None,
        owner: &person,
        app_namespace: &namespace,
        deleted: false,
        created_by: None,
        project_lead: None,
        asked_of: None,
        agent: None,
        made_for: None,
        full_access: true,
        decision_helper,
    };
    for (action, resource) in [
        (AccessAction::List, catalogue),
        (AccessAction::ChannelList, catalogue),
        (AccessAction::ChannelCreate, catalogue),
        (AccessAction::ChannelSettings, project),
        (AccessAction::Read, chat(false)),
        (AccessAction::Act, chat(false)),
        (AccessAction::ChangesGuideWrite, chat(false)),
        (AccessAction::ShareManage, chat(false)),
    ] {
        assert!(admitted(everything, action, resource), "{action:?}");
    }
    for (action, resource) in [
        (AccessAction::Read, chat(true)),
        (AccessAction::Erase, chat(false)),
        (AccessAction::ShareManage, chat(true)),
    ] {
        assert!(!admitted(everything, action, resource), "{action:?}");
    }
}
