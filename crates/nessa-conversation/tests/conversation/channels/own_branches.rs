use super::*;
use crate::application::{ChannelError, SettingsChange, SettingsOutcome};
use crate::domain::TwinOf;

#[tokio::test]
async fn spec_threadbranch_003_a_project_for_another_computer() {
    let fixture = Fixture::new();
    let root = TwinOf::new("gw_mac", ChannelId::default_channel()).unwrap();
    let mut asked = request(None);
    asked.twin_of = Some(root);
    let by = caller("person", "twin");
    let made = fixture
        .service
        .create_channel(by.clone(), by.owner(), "twin".into(), asked);
    let made = made.await.unwrap();
    assert!(!made.own_branches());
    let switch = crate::domain::ChannelSwitch::OwnBranches;
    let set = fixture
        .service
        .set_channel_switch(&by, made.id(), switch, true);
    assert_eq!(set.await, Err(ChannelError::Forbidden));
    assert!(fixture.settings.records.lock().unwrap().is_empty());
}

#[tokio::test]
async fn spec_threadbranch_003_the_change_is_written_down() {
    let fixture = Fixture::new();
    let made = fixture.channel("request-1", None).await;
    assert!(made.own_branches());
    let sets = |who, id: ChannelId, on| {
        let service = fixture.service.clone();
        async move {
            let by = caller(who, "switch");
            service
                .set_channel_switch(&by, &id, crate::domain::ChannelSwitch::OwnBranches, on)
                .await
        }
    };
    for (who, id) in [
        ("person", ChannelId::default_channel()),
        ("other", made.id().clone()),
    ] {
        assert_eq!(sets(who, id, false).await, Err(ChannelError::Forbidden));
    }
    assert_eq!(
        sets("person", made.id().clone(), true).await,
        Ok(made.clone())
    );
    assert!(fixture.settings.records.lock().unwrap().is_empty());
    let off = sets("person", made.id().clone(), false).await.unwrap();
    assert!(!off.own_branches() && off.coordinator_on());
    let records = fixture.settings.records.lock().unwrap().clone();
    let change = SettingsChange::OwnBranches {
        channel: made.id().clone(),
        before: true,
        after: false,
    };
    let outcomes: Vec<_> = records.iter().map(|record| &record.outcome).collect();
    let applied = SettingsOutcome::Applied {
        changed: true,
        coordinator: None,
    };
    assert_eq!(outcomes, [&SettingsOutcome::Requested, &applied]);
    for record in &records {
        assert_eq!(record.caller, caller("person", "switch"));
        assert_eq!(record.change, change);
    }
}
