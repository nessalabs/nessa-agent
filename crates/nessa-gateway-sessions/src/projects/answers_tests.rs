use std::path::PathBuf;

use nessa_auth_ports::domain::{OrganizationId, PrincipalId};
use nessa_conversation::domain::{
    ChannelDefaults, ChannelFolder, ChannelName, ChannelNotes, ChannelParts, ChannelPath,
    ChannelResources, ChannelTwin, PlaceBox, TwinOf,
};
use nessa_session_view::domain::ConversationModelId;
use nessa_types::agents::AgentId;
use serde_json::{json, to_value};

use super::*;

const ROOT: &str = if cfg!(windows) { "C:" } else { "" };

fn stored(n: u8, notes: &str) -> Channel {
    Channel::new(
        ChannelId::from_random([n; 10]),
        nessa_auth_ports::domain::Owner::person(
            OrganizationId::new("org").unwrap(),
            PrincipalId::new("person").unwrap(),
        ),
        ChannelParts {
            name: ChannelName::new(&format!("channel-{n}")).unwrap(),
            folder: ChannelFolder {
                path: ChannelPath::new(PathBuf::from(format!("{ROOT}/data/channels/{n}"))).unwrap(),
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
fn spec_sessarea_060_only_made_projects_are_listed_and_files_are_not_told() {
    let listing = |channels| ChannelListing {
        channels,
        places: Default::default(),
    };
    let one = listing(vec![stored(1, "private notes")]);
    let rows = to_value(listed(&one, None)).unwrap();
    assert_eq!(rows.as_array().map(Vec::len), Some(1));
    assert_eq!(rows[0]["coordinatorOn"], true);
    assert_eq!(rows[0]["agent"], "builder");
    assert_eq!(rows[0]["approvalMode"], "auto");
    assert_eq!(rows[0]["notes"], "private notes");
    assert!(rows[0].get("resources").is_none());
    assert!(listed(&listing(Vec::new()), None).unwrap().is_empty());
}

#[test]
fn spec_sessarea_060_a_list_goes_on_after_a_project() {
    let listing = ChannelListing {
        channels: vec![stored(1, ""), stored(2, "")],
        places: Default::default(),
    };
    let after = |id: &ChannelId| {
        let rows = listed(&listing, Some(id))?;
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
            channels: vec![made.clone(), stored(2, "")],
            places: [(made.id().clone(), place)].into_iter().collect(),
        },
        None,
    );
    let wire = serde_json::to_value(&list).unwrap();
    assert_eq!(
        wire[0]["place"],
        json!({ "revision": 1, "homeBox": box_id, "twins": [{ "box": box_id, "project": "ch_bbbbbbbbbb" }] })
    );
    assert_eq!(
        wire[0]["twinOf"],
        json!({ "gateway": "gw_mac", "project": "default" })
    );
    assert_eq!(
        wire[1]["place"],
        json!({ "revision": 0, "homeBox": null, "twins": [] })
    );
    assert_eq!(wire[1]["twinOf"], json!(null));
}
