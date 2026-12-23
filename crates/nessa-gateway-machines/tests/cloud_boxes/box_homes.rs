use super::*;
use crate::workspaces::application::{
    BoxGateway, CloudBoxAudit, CloudBoxAuditEvent, CloudBoxStore,
};
use crate::workspaces::domain::{Admitted, Cloud, CloudBoxName, CloudBoxRecord, CloudConnection};
use crate::workspaces::infrastructure::FileCloudBoxStore;
use nessa_auth::domain::{OrganizationId, PrincipalId};
use nessa_conversation::application::{
    ChannelError, ChannelStore, ConversationCaller, PlacedChannel,
};
use nessa_conversation::domain::{
    Channel, ChannelDefaults, ChannelFolder, ChannelId, ChannelName, ChannelNotes, ChannelParts,
    ChannelPath, ChannelResources, ChannelTwin,
};
use nessa_conversation_stores::infrastructure::{LocalChannelFolders, LocalChannelStore};
use nessa_protocol::agents::AgentId;
use nessa_protocol::conversation::domain::{ConversationApprovalMode, ConversationModelId};
use std::sync::Mutex;

struct Idle;
impl BoxGateway for Idle {
    fn drain<'a>(
        &'a self,
        _: Cloud,
        _: &'a CloudConnection,
        _: &'a str,
        _: &'a Admitted,
    ) -> BoxFuture<'a, Result<bool, CloudBoxError>> {
        Box::pin(async { Ok(true) })
    }
    fn reopen<'a>(
        &'a self,
        _: Cloud,
        _: &'a CloudConnection,
        _: &'a str,
        _: &'a Admitted,
    ) -> BoxFuture<'a, Result<(), CloudBoxError>> {
        Box::pin(async { Ok(()) })
    }
}

#[derive(Default)]
struct Audit(Mutex<Vec<CloudBoxAuditEvent>>);
impl CloudBoxAudit for Audit {
    fn record(&self, event: CloudBoxAuditEvent) -> Result<(), CloudBoxError> {
        self.0.lock().unwrap().push(event);
        Ok(())
    }
}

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
    let (service, _, _, _) =
        nessa_conversation_stores::conversation_test_support::fixture(Default::default());
    let channels = Arc::new(LocalChannelStore::open(&private.join("channels.sqlite3")).unwrap());
    service.bind_channels(
        channels.clone(),
        Arc::new(LocalChannelFolders::new(&private, None).unwrap()),
    );
    service.bind_settings_audit(Arc::new(
        nessa_conversation_stores::conversation_test_support::RecordingSettingsAudit::default(),
    ));
    let root = ChannelId::new("ch_aaaaaaaaaa").unwrap();
    channels
        .create(
            Channel::new(
                root.clone(),
                nessa_auth::domain::Owner::person(caller().organization_id, caller().principal_id),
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
    let store: Arc<dyn CloudBoxStore> =
        Arc::new(FileCloudBoxStore::new(directory.path().join("cloud-boxes")));
    let audit = Arc::new(Audit::default());
    let boxes = Arc::new(CloudBoxes::new(
        Vec::new(),
        store.clone(),
        Arc::new(Idle),
        audit.clone(),
    ));
    bind_box_homes(&service, &boxes);
    let held = CloudBoxId::parse("0b9d2f3e-1c4a-4f6b-8a7d-2e5c9f1b3a40").unwrap();
    store
        .append(
            &held,
            CloudBoxRecord::Provisioning {
                box_id: held.clone(),
                name: CloudBoxName::new("Cloud box").unwrap(),
                cloud: Cloud::Boat,
                created_at_ms: 1,
            },
        )
        .unwrap();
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
    let Ok(PlacedChannel::Made(_, place)) = service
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
    let refused = audit.0.lock().unwrap().last().cloned().unwrap();
    assert_eq!(refused.action, "delete_refused");
    assert_eq!(refused.box_id, held);
    assert_eq!(refused.cloud, Some(Cloud::Boat));
    assert_eq!(store.read(&held).unwrap().len(), 1);
    service
        .set_channel_home(&caller(), &root, 1, None)
        .await
        .unwrap();
    assert!(matches!(
        boxes.delete(&held, "principal").await,
        Err(CloudBoxError::AccountDisconnected)
    ));
}
