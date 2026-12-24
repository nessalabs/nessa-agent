use std::path::PathBuf;

use nessa_auth::domain::{OrganizationId, PrincipalId};
use nessa_conversation::domain::{
    ChannelDefaults, ChannelFolder, ChannelName, ChannelNotes, ChannelParts, ChannelPath,
    ChannelResources, ChannelTwin, DefaultCoordinator, PlaceBox, TwinOf,
};
use nessa_session_view::domain::{ConversationId, ConversationModelId};
use nessa_types::agents::AgentId;
use serde_json::{json, to_value};

use super::*;

fn person() -> nessa_auth::domain::Owner {
    nessa_auth::domain::Owner::person(
        OrganizationId::new("org").unwrap(),
        PrincipalId::new("person").unwrap(),
    )
}

fn stored(n: u8, notes: &str) -> Channel {
    Channel::new(
        ChannelId::from_random([n; 10]),
        nessa_auth::domain::Owner::person(
            OrganizationId::new("org").unwrap(),
            PrincipalId::new("person").unwrap(),
        ),
        ChannelParts {
            name: ChannelName::new(&format!("channel-{n}")).unwrap(),
            folder: ChannelFolder {
                path: ChannelPath::new(PathBuf::from(format!("/data/channels/{n}"))).unwrap(),
                made: true,
            },
            defaults: ChannelDefaults {
                agent: AgentId::parse("builder").unwrap(),
                model: ConversationModelId::new("test-model").unwrap(),
                mode: ConversationApprovalMode::Auto,
            },
            notes: ChannelNotes::new(notes).unwrap(),
            resources: ChannelResources::new(vec![]).unwrap(),
        },
        format!("request-{n}"),
        u64::from(n),
    )
    .unwrap()
}

#[test]
fn spec_sessarea_060_the_default_project_is_first_and_files_are_not_told() {
    let coordinator = ConversationId::new("6f1c3a52-0b7e-4d3a-9c55-2b8e1f0a9d41").unwrap();
    let listing = |coordinator: Option<DefaultCoordinator>| ChannelListing {
        default: Some(DefaultChannel {
            folder: "/work/default".to_owned(),
            coordinator,
            place: ChannelPlace::here(),
        }),
        channels: vec![stored(1, "private notes")],
        places: Default::default(),
    };
    let kept = DefaultCoordinator::new(coordinator.clone(), true);
    let rows = to_value(listed(&listing(Some(kept)), None, &person())).unwrap();
    assert_eq!(
        rows[0],
        json!({
            "channelId": "default", "name": "Conversations", "folder": "/work/default",
            "folderMade": false, "agent": null, "model": null, "approvalMode": "ask",
            "notes": "", "createdAtMs": 0,
            "coordinatorConversationId": coordinator.to_string(),
            "coordinatorOn": true,
            "place": { "version": 0, "homeBox": null, "twins": [] },
            "twinOf": null,
            "owner": { "kind": "person", "id": "person" }
        })
    );
    assert_eq!(rows[1]["coordinatorOn"], true);
    assert_eq!(rows[1]["agent"], "builder");
    assert_eq!(rows[1]["approvalMode"], "auto");
    assert_eq!(rows[1]["notes"], "private notes");
    assert!(rows[1].get("resources").is_none());

    let unkept = to_value(listed(&listing(None), None, &person())).unwrap();
    assert_eq!(unkept[0]["coordinatorConversationId"], json!(null));
    assert_eq!(unkept[0]["coordinatorOn"], false);
    let without = ChannelListing {
        default: None,
        channels: Vec::new(),
        places: Default::default(),
    };
    assert!(listed(&without, None, &person()).unwrap().is_empty());
}

#[test]
fn spec_sessarea_060_a_list_goes_on_after_a_project() {
    let listing = ChannelListing {
        default: None,
        channels: vec![stored(1, ""), stored(2, "")],
        places: Default::default(),
    };
    let after = |id: &ChannelId| {
        let rows = listed(&listing, Some(id), &person())?;
        Some(rows.into_iter().map(|row| row.name).collect::<Vec<_>>())
    };
    assert_eq!(after(listing.channels[0].id()).unwrap(), ["channel-2"]);
    assert!(after(listing.channels[1].id()).unwrap().is_empty());
    assert_eq!(after(stored(3, "").id()), None);
}

#[test]
fn spec_sessarea_060_a_listed_project_carries_its_place_and_its_root() {
    let box_id = "0b9d2f3e-1c4a-4f6b-8a7d-2e5c9f1b3a40";
    let twin = ChannelTwin::new(
        PlaceBox::new(box_id).unwrap(),
        ChannelId::new("ch_bbbbbbbbbb").unwrap(),
    )
    .unwrap();
    let place = ChannelPlace::here().homed(Some(&twin)).unwrap();
    let made = stored(1, "").with_twin_of(Some(
        TwinOf::new("gw_mac", ChannelId::default_channel()).unwrap(),
    ));
    let list = listed(
        &ChannelListing {
            default: None,
            channels: vec![made.clone(), stored(2, "")],
            places: [(made.id().clone(), place)].into_iter().collect(),
        },
        None,
        &person(),
    );
    let wire = serde_json::to_value(&list).unwrap();
    assert_eq!(
        wire[0]["place"],
        json!({ "version": 1, "homeBox": box_id, "twins": [{ "box": box_id, "channel": "ch_bbbbbbbbbb" }] })
    );
    assert_eq!(
        wire[0]["twinOf"],
        json!({ "gateway": "gw_mac", "channel": "default" })
    );
    assert_eq!(
        wire[1]["place"],
        json!({ "version": 0, "homeBox": null, "twins": [] })
    );
    assert_eq!(wire[1]["twinOf"], json!(null));
}
