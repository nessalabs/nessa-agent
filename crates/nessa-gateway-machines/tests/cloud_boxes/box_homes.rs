use super::*;
use crate::workspaces::{
    cloud_boxes_tests::world::{signed_in, World},
    domain::{CloudBoxState, Failure},
};
use nessa_auth_ports::domain::{OrganizationId, PrincipalId};
use nessa_conversation::application::{
    ChannelError, ChannelStore, ChannelsWiring, ConversationCaller, ConversationWiring,
    PlacedChannel,
};
use nessa_conversation::domain::{
    Channel, ChannelDefaults, ChannelFolder, ChannelId, ChannelName, ChannelNotes, ChannelParts,
    ChannelPath, ChannelResources, ChannelTwin,
};
use nessa_conversation_stores::infrastructure::{LocalChannelFolders, LocalChannelStore};
use nessa_session_view::domain::{ConversationApprovalMode, ConversationModelId};
use nessa_types::agents::AgentId;

fn caller() -> ConversationCaller {
    ConversationCaller {
        organization_id: OrganizationId::new("organization").unwrap(),
        principal_id: PrincipalId::new("principal").unwrap(),
        surface_id: "desktop".into(),
        action_id: "home".into(),
        person: None,
    }
}

#[tokio::test]
async fn a_box_that_is_a_home_is_not_deleted_and_only_a_held_box_becomes_one() {
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("conversations");
    nessa_local_storage::create_directory(&private).unwrap();
    let channels = Arc::new(LocalChannelStore::open(&private.join("channels.sqlite3")).unwrap());
    let world = World::new();
    let boxes = world.boxes.clone();
    bind_channel_box_homes(channels.clone(), &boxes);
    let (service, _, _, _) =
        nessa_conversation_stores::conversation_test_support::fixture_with_wiring(
            Default::default(),
            ConversationWiring {
                channels: Some(ChannelsWiring {
                    store: channels.clone(),
                    folders: Arc::new(LocalChannelFolders::new(&private, None).unwrap()),
                }),
                home_boxes: Some(held_cloud_boxes(&boxes)),
                settings_audit: Some(Arc::new(
                    nessa_conversation_stores::conversation_test_support::RecordingSettingsAudit::default(),
                )),
                ..ConversationWiring::default()
            },
        );
    let root = ChannelId::new("ch_aaaaaaaaaa").unwrap();
    channels
        .create(
            Channel::new(
                root.clone(),
                nessa_auth_ports::domain::Owner::person(
                    caller().organization_id,
                    caller().principal_id,
                ),
                ChannelParts {
                    name: ChannelName::new("project").unwrap(),
                    folder: ChannelFolder {
                        path: ChannelPath::new(private.clone()).unwrap(),
                        made: false,
                    },
                    defaults: ChannelDefaults {
                        agent: AgentId::CLAUDE,
                        model: ConversationModelId::new("test").unwrap(),
                        mode: ConversationApprovalMode::Ask,
                    },
                    notes: ChannelNotes::new("").unwrap(),
                    resources: ChannelResources::new(Vec::new()).unwrap(),
                },
                "root".into(),
                1,
            )
            .unwrap(),
        )
        .await
        .unwrap();
    let held = CloudBoxId::parse("0b9d2f3e-1c4a-4f6b-8a7d-2e5c9f1b3a40").unwrap();
    world.create(&held).await.unwrap();
    *world.vault.0.lock().unwrap() = Err(Failure::NotConfigured);
    let twin = |box_id: &str| {
        ChannelTwin::new(
            PlaceBox::new(box_id).unwrap(),
            ChannelId::new("ch_bbbbbbbbbb").unwrap(),
        )
        .unwrap()
    };
    assert_eq!(
        service
            .set_channel_home(
                &caller(),
                &root,
                0,
                Some(twin("7a1e4c2d-9b3f-4e8a-b6c5-1d2f3a4b5c60")),
            )
            .await,
        Err(ChannelError::BoxNotFound)
    );
    let Ok(PlacedChannel { place, .. }) = service
        .set_channel_home(&caller(), &root, 0, Some(twin(held.as_str())))
        .await
    else {
        panic!("a held box is a home")
    };
    assert_eq!(place.home().unwrap().as_str(), held.as_str());
    assert!(matches!(
        boxes.delete(&held, "principal").await,
        Err(CloudBoxError::InUse)
    ));
    let refused = world.event("remove_refused");
    assert_eq!(refused.box_id.as_ref(), Some(&held));
    assert_eq!(world.state(&held), CloudBoxState::Running);
    service
        .set_channel_home(&caller(), &root, 1, None)
        .await
        .unwrap();
    assert!(matches!(
        boxes.delete(&held, "principal").await,
        Err(CloudBoxError::AccountDisconnected)
    ));
    world.connect(signed_in("saurav"));
    assert!(boxes.delete(&held, "principal").await.unwrap());
}
