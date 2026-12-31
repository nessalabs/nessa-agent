use super::*;

#[tokio::test]
async fn only_the_owner_switches_a_coordinator_and_on_again_is_the_same_chat() {
    use crate::application::{ChannelError, SettingsChange, SettingsOutcome};
    let fixture = Fixture::new();
    let made = fixture.channel("request-1", None).await;
    assert!(made.coordinator_on());
    for (who, id) in [
        ("person", ChannelId::default_channel()),
        ("other", made.id().clone()),
        ("person", ChannelId::from_random([9; 10])),
    ] {
        assert_eq!(
            fixture
                .service
                .set_channel_switch(
                    &caller(who, "switch"),
                    &id,
                    crate::domain::ChannelSwitch::Coordinator,
                    false
                )
                .await,
            Err(ChannelError::Forbidden),
            "{who} switched {id:?}"
        );
    }
    let same = fixture
        .service
        .set_channel_switch(
            &caller("person", "switch"),
            made.id(),
            crate::domain::ChannelSwitch::Coordinator,
            true,
        )
        .await
        .unwrap();
    assert_eq!(same, made);
    assert!(fixture.settings.records.lock().unwrap().is_empty());
    let off = fixture
        .service
        .set_channel_switch(
            &caller("person", "switch"),
            made.id(),
            crate::domain::ChannelSwitch::Coordinator,
            false,
        )
        .await
        .unwrap();
    assert!(!off.coordinator_on());
    assert_eq!(off.coordinator_id(), made.coordinator_id());
    let on = fixture
        .service
        .set_channel_switch(
            &caller("person", "switch"),
            made.id(),
            crate::domain::ChannelSwitch::Coordinator,
            true,
        )
        .await
        .unwrap();
    assert!(on.coordinator_on());
    assert_eq!(on.coordinator_id(), made.coordinator_id());
    let listed = fixture
        .service
        .list_channels(&caller("person", "list"))
        .await
        .unwrap();
    assert!(listed
        .channels
        .iter()
        .any(|each| each.id() == made.id() && each.coordinator_on()));
    let records = fixture.settings.records.lock().unwrap().clone();
    assert_eq!(records.len(), 4);
    assert_eq!(records[0].caller, caller("person", "switch"));
    assert_eq!(
        records[0].change,
        SettingsChange::ChannelCoordinator {
            channel: made.id().clone(),
            before: true,
            after: false,
            coordinator: made.coordinator_id(),
        }
    );
    assert_eq!(
        records[2].change,
        SettingsChange::ChannelCoordinator {
            channel: made.id().clone(),
            before: false,
            after: true,
            coordinator: made.coordinator_id(),
        }
    );
    assert_eq!(
        fixture.settings.outcomes()[..2],
        [
            SettingsOutcome::Requested,
            SettingsOutcome::Applied {
                changed: true,
                coordinator: Some(made.coordinator_id()),
            },
        ]
    );
}

#[tokio::test]
async fn a_channel_made_without_a_coordinator_keeps_one_ready_to_turn_on() {
    let fixture = Fixture::new();
    let made = fixture
        .service
        .create_channel(
            caller("person", "quiet"),
            caller("person", "quiet").owner(),
            "quiet".into(),
            ChannelRequest {
                coordinator_on: false,
                ..request(None)
            },
        )
        .await
        .unwrap();
    assert!(!made.coordinator_on());
    let again = fixture
        .service
        .create_channel(
            caller("person", "quiet"),
            caller("person", "quiet").owner(),
            "quiet".into(),
            ChannelRequest {
                coordinator_on: false,
                ..request(None)
            },
        )
        .await
        .unwrap();
    assert_eq!(again, made);
    let on = fixture
        .service
        .set_channel_switch(
            &caller("person", "switch"),
            made.id(),
            crate::domain::ChannelSwitch::Coordinator,
            true,
        )
        .await
        .unwrap();
    assert!(on.coordinator_on());
    assert_eq!(on.coordinator_id(), made.coordinator_id());
}

#[tokio::test]
async fn a_switch_that_cannot_be_recorded_is_refused_and_changes_nothing() {
    use crate::application::ChannelError;
    let fixture = Fixture::new();
    let made = fixture.channel("request-1", None).await;
    fixture
        .settings
        .failing
        .store(true, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(
        fixture
            .service
            .set_channel_switch(
                &caller("person", "switch"),
                made.id(),
                crate::domain::ChannelSwitch::Coordinator,
                false
            )
            .await,
        Err(ChannelError::Unavailable)
    );
    let listed = fixture
        .service
        .list_channels(&caller("person", "list"))
        .await
        .unwrap();
    assert!(listed
        .channels
        .iter()
        .any(|each| each.id() == made.id() && each.coordinator_on()));
}

#[tokio::test]
async fn a_coordinator_switch_that_cannot_be_recorded_is_refused_and_changes_nothing() {
    use crate::application::ChannelError;
    let fixture = Fixture::new();
    let made = fixture.channel("request-1", None).await;
    fixture
        .settings
        .failing
        .store(true, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(
        fixture
            .service
            .set_channel_switch(
                &caller("person", "switch"),
                made.id(),
                crate::domain::ChannelSwitch::Coordinator,
                false
            )
            .await,
        Err(ChannelError::Unavailable)
    );
    let listed = fixture
        .service
        .list_channels(&caller("person", "list"))
        .await
        .unwrap();
    let kept = listed
        .channels
        .iter()
        .find(|each| each.id() == made.id())
        .unwrap();
    assert!(kept.coordinator_on());
    assert_eq!(kept.coordinator_id(), made.coordinator_id());
}

#[tokio::test]
async fn a_channels_threads_run_here_and_are_told_its_folder() {
    let fixture = Fixture::new();
    let made = fixture
        .service
        .create_channel(
            caller("person", "make"),
            caller("person", "make").owner(),
            "make".into(),
            request(None),
        )
        .await
        .unwrap();
    let thread = new_id();
    fixture
        .service
        .create(
            thread.clone(),
            caller("person", "thread"),
            RequestedConversation {
                channel: Some(made.id().clone()),
                ..RequestedConversation::default()
            },
        )
        .await
        .unwrap();
    let told = fixture
        .service
        .agent_place(&thread)
        .await
        .unwrap()
        .expect("a channel's thread")
        .instructions;
    assert!(told.contains(made.folder().path.as_str()), "{told}");
    fixture.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_conversation_keeps_the_style_it_started_with_and_only_the_owner_sets_a_channels() {
    use crate::domain::{ReplyStyle, StyleRole};
    let fixture = Fixture::new();
    let channel = fixture.channel("styles", None).await;
    let person = caller("person", "style");
    let read = fixture
        .service
        .reply_styles(&person, Some(channel.id().clone()))
        .await
        .unwrap();
    assert_eq!(read.effective(StyleRole::Thread), ReplyStyle::Plain);
    let one_line = ReplyStyle::custom("Answer in one line.").unwrap();
    fixture
        .service
        .set_reply_style(&person, None, StyleRole::Thread, Some(one_line.clone()))
        .await
        .unwrap();
    let read = fixture
        .service
        .set_reply_style(
            &person,
            Some(channel.id().clone()),
            StyleRole::Coordinator,
            Some(ReplyStyle::Off),
        )
        .await
        .unwrap();
    assert_eq!(read.effective(StyleRole::Thread), one_line);
    assert_eq!(read.effective(StyleRole::Coordinator), ReplyStyle::Off);
    assert_eq!(
        fixture.settings.outcomes(),
        [
            crate::application::SettingsOutcome::Requested,
            crate::application::SettingsOutcome::Applied {
                changed: true,
                coordinator: None
            },
            crate::application::SettingsOutcome::Requested,
            crate::application::SettingsOutcome::Applied {
                changed: true,
                coordinator: None
            },
        ]
    );
    fixture.source.styles.lock().unwrap().clear();
    let id = new_id();
    fixture
        .service
        .create(
            id.clone(),
            caller("person", "create"),
            RequestedConversation {
                channel: Some(channel.id().clone()),
                ..RequestedConversation::default()
            },
        )
        .await
        .unwrap();
    let told = std::mem::take(&mut *fixture.source.styles.lock().unwrap());
    assert!(
        told.contains(&Some("Answer in one line.".to_owned())),
        "{told:?}"
    );
    fixture
        .service
        .set_reply_style(&person, None, StyleRole::Thread, None)
        .await
        .unwrap();
    assert_eq!(
        fixture.role_and_style(&id).await.unwrap(),
        (None, Some("Answer in one line.".to_owned()))
    );
    let coordinator = channel.coordinator_id();
    fixture
        .service
        .create(
            coordinator.clone(),
            caller("person", "create-main"),
            RequestedConversation {
                channel: Some(channel.id().clone()),
                ..RequestedConversation::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(
        fixture.role_and_style(&coordinator).await.unwrap(),
        (StyleRole::Coordinator.job().map(str::to_owned), None)
    );
    assert!(StyleRole::Coordinator.job().is_some());
    for (chat, posts_only) in [(&coordinator, Some(true)), (&id, None)] {
        let view = fixture
            .service
            .read(chat.clone(), caller("person", "read"))
            .await
            .unwrap();
        assert_eq!(view.posts_only, posts_only);
    }
    let other = caller("someone-else", "style");
    assert!(matches!(
        fixture
            .service
            .set_reply_style(&other, Some(channel.id().clone()), StyleRole::Thread, None)
            .await,
        Err(ConversationError::ChannelNotFound)
    ));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn style_changes_at_once_each_record_what_they_replaced() {
    use crate::application::{SettingsChange, SettingsOutcome};
    use crate::domain::{ReplyStyle, StyleRole};
    let fixture = Fixture::new();
    let person = caller("person", "style");
    for round in 0..8 {
        fixture.settings.records.lock().unwrap().clear();
        let (first, second) = if round % 2 == 0 {
            (ReplyStyle::Off, ReplyStyle::Plain)
        } else {
            (ReplyStyle::Plain, ReplyStyle::Off)
        };
        let set = |choice: ReplyStyle| {
            let service = fixture.service.clone();
            let person = person.clone();
            tokio::spawn(async move {
                service
                    .set_reply_style(&person, None, StyleRole::Thread, Some(choice))
                    .await
                    .unwrap()
            })
        };
        let (a, b) = tokio::join!(set(first), set(second));
        a.unwrap();
        b.unwrap();
        let befores: Vec<_> = fixture
            .settings
            .records
            .lock()
            .unwrap()
            .iter()
            .filter(|record| record.outcome == SettingsOutcome::Requested)
            .map(|record| match &record.change {
                SettingsChange::ReplyStyle { before, .. } => before.clone(),
                other => panic!("not a style change: {other:?}"),
            })
            .collect();
        let unique: std::collections::HashSet<_> =
            befores.iter().map(|before| format!("{before:?}")).collect();
        assert_eq!(unique.len(), befores.len(), "round {round}: {befores:?}");
        fixture
            .service
            .set_reply_style(&person, None, StyleRole::Thread, None)
            .await
            .unwrap();
    }
    fixture.service.shutdown().await.unwrap();
}
