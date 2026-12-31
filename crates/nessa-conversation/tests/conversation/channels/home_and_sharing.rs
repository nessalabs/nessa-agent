use super::*;

#[derive(Default)]
struct HeldBoxes(Mutex<HashSet<String>>);

impl crate::application::HomeBoxes for HeldBoxes {
    fn hold<'a>(
        &'a self,
        box_id: &'a crate::domain::PlaceBox,
    ) -> crate::application::ConversationFuture<'a, Option<crate::application::HomeBoxHold>> {
        let held = self.0.lock().unwrap().contains(box_id.as_str());
        Box::pin(async move { Ok(held.then(|| crate::application::HomeBoxHold::new(()))) })
    }
}

const HELD_BOX: &str = "0b9d2f3e-1c4a-4f6b-8a7d-2e5c9f1b3a40";
const OTHER_BOX: &str = "7a1e4c2d-9b3f-4e8a-b6c5-1d2f3a4b5c60";

fn home(box_id: &str, seed: u8) -> crate::domain::ChannelTwin {
    crate::domain::ChannelTwin::new(
        crate::domain::PlaceBox::new(box_id).unwrap(),
        ChannelId::from_random([seed; 10]),
    )
    .unwrap()
}

fn fixture_with_held() -> (Fixture, Arc<HeldBoxes>) {
    let boxes = Arc::new(HeldBoxes::default());
    boxes.0.lock().unwrap().insert(HELD_BOX.to_owned());
    let boxes_for_wiring = boxes.clone();
    let fixture = Fixture::built_with_wiring(
        ProviderSessionErasers::default(),
        None,
        |_| in_process_environment().into(),
        access_policy(),
        |_, _, wiring| {
            wiring.home_boxes = Some(boxes_for_wiring);
        },
    );
    (fixture, boxes)
}

fn placed(result: crate::application::PlacedChannel) -> crate::domain::ChannelPlace {
    result.place
}

#[tokio::test]
async fn a_channels_home_moves_only_from_the_version_read_and_only_to_a_held_box() {
    use crate::application::{ChannelError, HomeAt, SettingsChange, SettingsOutcome};
    let (fixture, boxes) = fixture_with_held();
    let made = fixture.channel("project", None).await;
    let who = caller("person", "home");
    assert_eq!(
        fixture
            .service
            .set_channel_home(&who, made.id(), 0, Some(home(OTHER_BOX, 1)))
            .await,
        Err(ChannelError::BoxNotFound)
    );
    assert_eq!(
        fixture
            .service
            .set_channel_home(&who, made.id(), 1, Some(home(HELD_BOX, 1)))
            .await,
        Err(ChannelError::PlaceChanged)
    );
    assert!(fixture.settings.records.lock().unwrap().is_empty());
    let first = placed(
        fixture
            .service
            .set_channel_home(&who, made.id(), 0, Some(home(HELD_BOX, 1)))
            .await
            .unwrap(),
    );
    assert_eq!(first.version(), 1);
    assert_eq!(first.home_twin(), Some(&home(HELD_BOX, 1)));
    boxes.0.lock().unwrap().insert(OTHER_BOX.to_owned());
    let second = placed(
        fixture
            .service
            .set_channel_home(&who, made.id(), 1, Some(home(HELD_BOX, 2)))
            .await
            .unwrap(),
    );
    assert_eq!(second.version(), 2);
    assert_eq!(second.twins(), [home(HELD_BOX, 2)]);
    let back = placed(
        fixture
            .service
            .set_channel_home(&who, made.id(), 2, None)
            .await
            .unwrap(),
    );
    assert_eq!((back.version(), back.home()), (3, None));
    assert_eq!(back.twins(), [home(HELD_BOX, 2)]);
    assert_eq!(
        fixture
            .service
            .set_channel_home(&who, made.id(), 2, None)
            .await,
        Err(ChannelError::PlaceChanged)
    );
    let listed = fixture.service.list_channels(&who).await.unwrap();
    assert_eq!(listed.places.get(made.id()), Some(&back));
    let records = fixture.settings.records.lock().unwrap().clone();
    assert_eq!(records.len(), 6);
    assert_eq!(
        records[2].change,
        SettingsChange::ChannelHome {
            channel: made.id().clone(),
            before: HomeAt {
                version: 1,
                home: Some(home(HELD_BOX, 1)),
            },
            after: HomeAt {
                version: 2,
                home: Some(home(HELD_BOX, 2)),
            },
        }
    );
    assert_eq!(
        fixture.settings.outcomes()[..2],
        [
            SettingsOutcome::Requested,
            SettingsOutcome::Applied {
                changed: true,
                coordinator: None,
            },
        ]
    );
    assert_eq!(
        fixture
            .service
            .set_channel_home(&caller("stranger", "home"), made.id(), 3, None)
            .await,
        Err(ChannelError::Forbidden)
    );
}

#[tokio::test]
async fn spec_noproject_002_no_project_has_no_settings_and_is_not_listed() {
    use crate::application::ChannelError;
    let (fixture, _) = fixture_with_held();
    let who = caller("person", "home");
    let none = ChannelId::default_channel();
    let listed = fixture.service.list_channels(&who).await.unwrap();
    assert!(listed.channels.is_empty() && listed.places.is_empty());
    assert_eq!(
        fixture
            .service
            .set_channel_home(&who, &none, 0, Some(home(HELD_BOX, 1)))
            .await,
        Err(ChannelError::Forbidden)
    );
    assert_eq!(
        fixture
            .service
            .set_channel_switch(
                &who,
                &none,
                crate::domain::ChannelSwitch::Coordinator,
                false
            )
            .await,
        Err(ChannelError::Forbidden)
    );
    assert_eq!(
        fixture
            .service
            .channel_icon(&who, &none, |_| None::<()>)
            .await,
        Err(ChannelError::Forbidden)
    );
    assert_eq!(
        fixture.service.pack_channel_folder(&who, &none).await.err(),
        Some(ChannelError::Forbidden)
    );
    assert!(fixture.settings.records.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_home_is_never_moved_to_a_box_with_no_box_store_bound() {
    let fixture = Fixture::new();
    let made = fixture.channel("project", None).await;
    assert_eq!(
        fixture
            .service
            .set_channel_home(
                &caller("person", "home"),
                made.id(),
                0,
                Some(home(HELD_BOX, 1)),
            )
            .await,
        Err(crate::application::ChannelError::BoxNotFound)
    );
}

#[tokio::test]
async fn a_home_switch_is_recorded_before_and_after_and_an_audit_failure_blocks_it() {
    use crate::application::{ChannelError, SettingsOutcome};
    use std::sync::atomic::Ordering;
    let (fixture, _) = fixture_with_held();
    let made = fixture.channel("project", None).await;
    let who = caller("person", "home");
    fixture.settings.failing.store(true, Ordering::SeqCst);
    assert_eq!(
        fixture
            .service
            .set_channel_home(&who, made.id(), 0, Some(home(HELD_BOX, 1)))
            .await,
        Err(ChannelError::Unavailable)
    );
    fixture.settings.failing.store(false, Ordering::SeqCst);
    let listed = fixture.service.list_channels(&who).await.unwrap();
    assert_eq!(
        listed
            .places
            .get(made.id())
            .map_or(0, |place| place.version()),
        0
    );
    let file = fixture
        ._directory
        .path()
        .join("gateway")
        .join("channels.sqlite3");
    nessa_data::local::rusqlite::Connection::open(&file)
        .unwrap()
        .execute_batch(
            "CREATE TRIGGER refuse_places BEFORE INSERT ON channel_places \
             BEGIN SELECT RAISE(ABORT, 'refused'); END;",
        )
        .unwrap();
    assert_eq!(
        fixture
            .service
            .set_channel_home(&who, made.id(), 0, Some(home(HELD_BOX, 1)))
            .await,
        Err(ChannelError::Storage)
    );
    assert_eq!(
        fixture.settings.outcomes(),
        [SettingsOutcome::Requested, SettingsOutcome::Failed]
    );
}

struct NoTeams;

impl nessa_auth_ports::application::group_admin::GroupClosureReader for NoTeams {
    fn closure(
        &self,
        _: &nessa_auth_ports::domain::OrganizationId,
        _: &nessa_auth_ports::domain::PrincipalId,
    ) -> Result<
        nessa_auth_ports::application::group_admin::GroupClosure,
        nessa_auth_ports::application::ports::AccessError,
    > {
        Ok(nessa_auth_ports::application::group_admin::GroupClosure {
            revision: 1,
            groups: Vec::new(),
            stands_for: None,
        })
    }
}

#[derive(Default)]
struct SharesFor {
    shared: Mutex<Vec<String>>,
    channel_of: Mutex<std::collections::HashMap<String, String>>,
}

impl nessa_auth_ports::application::resource_shares::ShareRows for SharesFor {
    fn reaching(
        &self,
        _: &nessa_auth_ports::domain::OrganizationId,
        resource: nessa_auth_ports::application::resource_shares::SharedResource<'_>,
    ) -> Result<
        Vec<nessa_auth_ports::application::resource_shares::ShareRow>,
        nessa_auth_ports::application::ports::AccessError,
    > {
        let shared = self.shared.lock().unwrap();
        let channel = self.channel_of.lock().unwrap().get(resource.id).cloned();
        Ok(shared
            .iter()
            .filter(|id| id.as_str() == resource.id || Some(id.as_str()) == channel.as_deref())
            .map(
                |_| nessa_auth_ports::application::resource_shares::ShareRow {
                    subject: nessa_auth_ports::domain::OwnerRef::Person(
                        nessa_auth_ports::domain::PrincipalId::new("kai").unwrap(),
                    ),
                    role: nessa_auth_ports::application::resource_shares::ShareRole::Read,
                    ends_at_ms: None,
                },
            )
            .collect())
    }
}

async fn said_in(fixture: &Fixture, channel: &Channel, request: &str) -> ConversationId {
    let id = new_id();
    fixture
        .service
        .create(
            id.clone(),
            caller("person", request),
            RequestedConversation {
                channel: Some(channel.id().clone()),
                ..RequestedConversation::default()
            },
        )
        .await
        .unwrap();
    fixture
        .service
        .submit(
            id.clone(),
            caller("person", &format!("{request}-say")),
            "say".to_owned(),
            SubmittedMessage {
                uploads: Vec::new(),
                text: "hello".into(),
                ..SubmittedMessage::default()
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    id
}

async fn kai_sees(fixture: &Fixture, channel: &Channel) -> Vec<String> {
    let mut seen: Vec<String> = fixture
        .service
        .shared_chats(&caller("kai", "chats"), channel.id().as_str())
        .await
        .unwrap()
        .chats
        .into_iter()
        .map(|entry| entry.conversation_id)
        .collect();
    seen.sort();
    seen
}

#[tokio::test]
async fn a_projects_chats_are_listed_to_a_person_only_as_each_ones_share_reaches_them() {
    let shares = Arc::new(SharesFor::default());
    let policy = CedarConversationAccessPolicy::new()
        .unwrap()
        .with_groups(Arc::new(NoTeams))
        .with_shares(shares.clone());
    let fixture = Fixture::with_policy(Arc::new(policy));
    let channel = fixture.channel("project", None).await;
    let first = said_in(&fixture, &channel, "first").await;
    let second = said_in(&fixture, &channel, "second").await;
    for id in [&first, &second] {
        shares
            .channel_of
            .lock()
            .unwrap()
            .insert(id.to_string(), channel.id().as_str().to_owned());
    }
    let mut both = vec![first.to_string(), second.to_string()];
    both.sort();
    tokio::time::timeout(std::time::Duration::from_secs(3), async {
        loop {
            let listed = fixture
                .service
                .shared_chats(&caller("person", "chats"), channel.id().as_str())
                .await
                .unwrap();
            if listed.chats.len() == 2 {
                assert!(listed.complete);
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the owner reads both chats of their project");

    assert!(
        kai_sees(&fixture, &channel).await.is_empty(),
        "nothing is shared"
    );
    shares.shared.lock().unwrap().push(first.to_string());
    assert_eq!(
        kai_sees(&fixture, &channel).await,
        vec![first.to_string()],
        "a share of one chat reaches that chat and not its project's other one"
    );
    shares
        .shared
        .lock()
        .unwrap()
        .push(channel.id().as_str().to_owned());
    assert_eq!(
        kai_sees(&fixture, &channel).await,
        both,
        "a project share reaches every chat"
    );
    shares.shared.lock().unwrap().clear();
    assert!(
        kai_sees(&fixture, &channel).await.is_empty(),
        "a stopped share lists none"
    );
    assert!(fixture
        .service
        .shared_chats(&caller("kai", "chats"), "not-a-project")
        .await
        .unwrap()
        .chats
        .is_empty());
}
