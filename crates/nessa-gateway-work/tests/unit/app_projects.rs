use super::*;
use nessa_conversation::application::{ChannelsWiring, ConversationLimits, ConversationWiring};
use nessa_conversation_stores::conversation_test_support;
use nessa_conversation_stores::infrastructure::{LocalChannelFolders, LocalChannelStore};

struct Rooms {
    service: Arc<ConversationService>,
    _folder: tempfile::TempDir,
}

fn rooms() -> Rooms {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path().join("gateway");
    nessa_local_storage::create_directory(&root).unwrap();
    let (service, _, _, _) = conversation_test_support::fixture_with_wiring(
        ConversationLimits::default(),
        ConversationWiring {
            channels: Some(ChannelsWiring {
                store: Arc::new(LocalChannelStore::open(&root.join("channels.sqlite3")).unwrap()),
                folders: Arc::new(LocalChannelFolders::new(&root, None).unwrap()),
            }),
            chat_parts: Some(nessa_conversation::application::ChatPartsWiring::disabled()),
            ..ConversationWiring::default()
        },
    );
    Rooms {
        service: Arc::new(service),
        _folder: folder,
    }
}

fn projects(rooms: &Rooms, model: &str) -> ServiceAppProjects {
    ServiceAppProjects {
        service: Arc::clone(&rooms.service),
        agent: AgentId::CLAUDE,
        model: ConversationModelId::new(model).unwrap(),
    }
}

fn owner() -> AppsCaller {
    AppsCaller {
        organization_id: "org".into(),
        principal_id: "person".into(),
        credential_id: "desktop".into(),
        audience_id: "gateway".into(),
    }
}

fn app(id: &str) -> AppActor {
    AppActor {
        organization_id: "org".into(),
        principal_id: format!("app:person:{id}"),
        acts_for: "person".into(),
        surface_id: "desktop".into(),
    }
}

#[tokio::test]
async fn spec_plugin_008_a_retry_after_the_defaults_changed_finds_the_same_project() {
    let rooms = rooms();
    let first = projects(&rooms, "first-model")
        .make_project(&owner(), &app("notes"), "setup-i1".into(), "Notes".into())
        .await
        .unwrap();
    let again = projects(&rooms, "other-model")
        .make_project(&owner(), &app("notes"), "setup-i1".into(), "Notes".into())
        .await
        .unwrap();
    assert_eq!(again, first);
    let reinstall = projects(&rooms, "other-model")
        .make_project(&owner(), &app("notes"), "setup-i2".into(), "Notes".into())
        .await
        .unwrap();
    assert_ne!(reinstall, first, "a reinstall gets a new project");
}

#[tokio::test]
async fn spec_plugin_008_a_kept_project_made_for_another_app_is_not_taken() {
    let rooms = rooms();
    projects(&rooms, "first-model")
        .make_project(&owner(), &app("notes"), "setup-i1".into(), "Notes".into())
        .await
        .unwrap();
    let other = projects(&rooms, "first-model")
        .make_project(&owner(), &app("tasks"), "setup-i1".into(), "Tasks".into())
        .await;
    assert_eq!(other, Err(ConversationsUnavailable));
}

fn signed_in(principal: &str) -> AppsCaller {
    AppsCaller {
        principal_id: principal.into(),
        credential_id: format!("{principal}-credential"),
        ..owner()
    }
}

#[tokio::test]
async fn spec_plugin_021_every_sign_in_finds_the_one_project_and_any_removes_it() {
    let rooms = rooms();
    let projects = projects(&rooms, "first-model");
    let notes = app("notes");
    let made = projects
        .make_project(
            &signed_in("terminal"),
            &notes,
            "setup-i1".into(),
            "Notes".into(),
        )
        .await
        .unwrap();
    let found = projects
        .make_project(
            &signed_in("window"),
            &notes,
            "setup-i1".into(),
            "Notes".into(),
        )
        .await
        .unwrap();
    assert_eq!(found, made);
    let id = ChannelId::new(&made).unwrap();
    let kept = rooms.service.channel_owner(&id).await.unwrap().unwrap();
    assert_eq!(
        kept.subject(),
        &OwnerRef::Person(PrincipalId::new("person").unwrap())
    );

    let conversations = ServiceAppConversations(Arc::clone(&rooms.service));
    conversations
        .remove_project(
            &signed_in("terminal"),
            &notes,
            "uninstall-1".into(),
            made.clone(),
        )
        .await
        .unwrap();
    assert!(matches!(
        rooms.service.channel_owner(&id).await,
        Err(ConversationError::ChannelNotFound)
    ));
    conversations
        .remove_project(&signed_in("window"), &notes, "uninstall-1".into(), made)
        .await
        .unwrap();
}

#[tokio::test]
async fn spec_plugin_021_a_project_kept_for_another_sign_in_is_still_removed() {
    let rooms = rooms();
    let projects = projects(&rooms, "first-model");
    let before = AppActor {
        acts_for: "terminal".into(),
        ..app("notes")
    };
    let made = projects
        .make_project(
            &signed_in("terminal"),
            &before,
            "setup-i1".into(),
            "Notes".into(),
        )
        .await
        .unwrap();
    let conversations = ServiceAppConversations(Arc::clone(&rooms.service));
    let other = conversations
        .remove_project(&owner(), &app("tasks"), "uninstall-0".into(), made.clone())
        .await;
    assert_eq!(other, Err(ConversationsUnavailable));
    conversations
        .remove_project(&owner(), &app("notes"), "uninstall-1".into(), made.clone())
        .await
        .unwrap();
    assert!(matches!(
        rooms
            .service
            .channel_owner(&ChannelId::new(&made).unwrap())
            .await,
        Err(ConversationError::ChannelNotFound)
    ));
}
