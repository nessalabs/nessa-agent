// The app's project through the real conversation service and channel
// store: a retried setup step finds the project the first attempt made,
// even after the project defaults changed, and a request id already used
// for a project made for something else is refused.
use super::*;
use crate::conversation::application::ConversationLimits;
use crate::conversation::infrastructure::{LocalChannelFolders, LocalChannelStore};
use crate::conversation_test_support;

struct Rooms {
    service: Arc<ConversationService>,
    _folder: tempfile::TempDir,
}

fn rooms() -> Rooms {
    let (service, _, _, _) = conversation_test_support::fixture(ConversationLimits::default());
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path().join("gateway");
    nessa_local_storage::create_directory(&root).unwrap();
    service.bind_channels(
        Arc::new(LocalChannelStore::open(&root.join("channels.sqlite3")).unwrap()),
        Arc::new(LocalChannelFolders::new(&root, None).unwrap()),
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
