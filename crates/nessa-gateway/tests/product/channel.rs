//! `channel.create` reads only a channel it can keep; `channel.list` puts
//! the default channel first and never answers past one frame; each refusal
//! has its own code.
use super::*;
use crate::conversation::domain::{
    ChannelFolder, ChannelParts, DefaultCoordinator, MAX_CHANNEL_TWINS, MAX_TWIN_GATEWAY_BYTES,
};
use crate::conversation_test_support::absolute;
use nessa_auth::domain::{OrganizationId, PrincipalId};
use nessa_protocol::conversation::domain::ConversationId;
use nessa_protocol::protocol::ResponseFrame;
use serde_json::json;

fn params(value: serde_json::Value) -> ChannelCreateParams {
    serde_json::from_value(value).unwrap()
}

#[test]
fn a_create_reads_into_a_channel_request_with_ask_by_default() {
    let request = channel_request(&params(json!({
        "requestId": "r1",
        "name": "  design-review ",
        "agent": "codex",
        "model": "gpt-5.6-terra",
        "notes": "Check every export.",
        "resources": [absolute("/work/brand-kit"), absolute("/work/tokens.json")]
    })))
    .unwrap();
    assert_eq!(request.name.as_str(), "design-review");
    assert_eq!(request.folder, None);
    assert_eq!(request.defaults.agent, AgentId::CODEX);
    assert_eq!(request.defaults.mode, ConversationApprovalMode::Ask);
    assert_eq!(request.resources.paths().len(), 2);
    let chosen = channel_request(&params(json!({
        "requestId": "r1", "name": "x", "agent": "claude", "model": "m",
        "folder": absolute("/work/repo"), "approvalMode": "full"
    })))
    .unwrap();
    assert_eq!(chosen.folder.unwrap().as_str(), absolute("/work/repo"));
    assert_eq!(chosen.defaults.mode, ConversationApprovalMode::Full);
}

#[test]
fn a_create_that_is_not_a_channel_is_refused_before_the_service() {
    for refused in [
        json!({"requestId": "r", "name": " ", "agent": "codex", "model": "m"}),
        json!({"requestId": "r", "name": "x", "agent": "No Body", "model": "m"}),
        json!({"requestId": "r", "name": "x", "agent": "codex", "model": "m", "folder": "relative"}),
        json!({"requestId": "r", "name": "x", "agent": "codex", "model": "m", "resources": [absolute("/a"), absolute("/a")]}),
        json!({"requestId": "r", "name": "x", "agent": "codex", "model": "m", "notes": "bell\u{7}"}),
    ] {
        assert!(
            channel_request(&params(refused.clone())).is_none(),
            "{refused}"
        );
    }
    // A channel names no computer: its agents run here (ADR 1417), so a
    // placement is not even read.
    assert!(serde_json::from_value::<ChannelCreateParams>(
        json!({"requestId": "r", "name": "x", "agent": "codex", "model": "m", "threadPlacement": "local"})
    )
    .is_err());
}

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
                path: ChannelPath::new(PathBuf::from(absolute(&format!("/data/channels/{n}"))))
                    .unwrap(),
                made: true,
            },
            defaults: ChannelDefaults {
                agent: AgentId::CLAUDE,
                model: ConversationModelId::new("claude-x").unwrap(),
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
fn a_list_starts_with_the_default_channel_and_lists_notes_but_not_files() {
    let coordinator = ConversationId::new("6f1c3a52-0b7e-4d3a-9c55-2b8e1f0a9d41").unwrap();
    let list = listed(
        ChannelListing {
            default: Some(DefaultChannel {
                folder: absolute("/work/default"),
                coordinator: Some(DefaultCoordinator::new(coordinator.clone(), true)),
                place: ChannelPlace::here(),
            }),
            channels: vec![stored(1, "private notes")],
            places: Default::default(),
        },
        None,
        &person(),
    );
    let wire = serde_json::to_value(&list).unwrap();
    // The default channel has its owner's coordinator, on until turned off.
    assert_eq!(
        wire["channels"][0],
        json!({
            "channelId": "default", "name": "Conversations", "folder": absolute("/work/default"),
            "folderMade": false, "agent": null, "model": null, "approvalMode": "ask",
            "notes": "", "createdAtMs": 0,
            "coordinatorConversationId": coordinator.to_string(),
            "coordinatorOn": true,
            "place": { "version": 0, "homeBox": null, "twins": [] },
            "twinOf": null,
            "owner": { "kind": "person", "id": "person" }
        })
    );
    // With no channel store there is none to name.
    let unkept = listed(
        ChannelListing {
            default: Some(DefaultChannel {
                folder: absolute("/work/default"),
                coordinator: None,
                place: ChannelPlace::here(),
            }),
            channels: vec![],
            places: Default::default(),
        },
        None,
        &person(),
    );
    let unkept = serde_json::to_value(&unkept).unwrap();
    assert_eq!(
        unkept["channels"][0]["coordinatorConversationId"],
        json!(null)
    );
    assert_eq!(unkept["channels"][0]["coordinatorOn"], false);
    // A made channel's coordinator is on until the person turns it off.
    assert_eq!(wire["channels"][1]["coordinatorOn"], true);
    assert_eq!(wire["channels"][1]["agent"], "claude");
    assert_eq!(wire["channels"][1]["approvalMode"], "auto");
    // Its notes are listed, so a twin on a box can be told the same; its
    // files are paths on this gateway and are not.
    assert_eq!(wire["channels"][1]["notes"], "private notes");
    assert!(wire["channels"][1].get("resources").is_none());
    assert!(list.complete);
    let without = listed(
        ChannelListing {
            default: None,
            channels: vec![],
            places: Default::default(),
        },
        None,
        &person(),
    );
    assert!(without.channels.is_empty());
}

/// The `index`th of many channels, each with a folder near the longest a
/// path may be.
fn long(index: u16) -> Channel {
    let mut bytes = [0; 10];
    bytes[0] = (index & 0x1f) as u8;
    bytes[1] = ((index >> 5) & 0x1f) as u8;
    Channel::new(
        ChannelId::from_random(bytes),
        nessa_auth::domain::Owner::person(
            OrganizationId::new("org").unwrap(),
            PrincipalId::new("person").unwrap(),
        ),
        ChannelParts {
            name: ChannelName::new(&format!("channel-{index}")).unwrap(),
            folder: ChannelFolder {
                path: ChannelPath::new(PathBuf::from(absolute(&format!("/{}", "f".repeat(4000)))))
                    .unwrap(),
                made: false,
            },
            defaults: ChannelDefaults {
                agent: AgentId::CLAUDE,
                model: ConversationModelId::new("claude-x").unwrap(),
                mode: ConversationApprovalMode::Auto,
            },
            notes: ChannelNotes::new("").unwrap(),
            resources: ChannelResources::new(vec![]).unwrap(),
        },
        format!("request-{index}"),
        u64::from(index),
    )
    .unwrap()
    .with_twin_of(Some(
        TwinOf::new(
            &"g".repeat(MAX_TWIN_GATEWAY_BYTES),
            ChannelId::default_channel(),
        )
        .unwrap(),
    ))
}

fn fullest_place() -> ChannelPlace {
    (0..MAX_CHANNEL_TWINS).fold(ChannelPlace::here(), |place, index| {
        place
            .homed(Some(
                &ChannelTwin::new(
                    PlaceBox::new(&format!("00000000-0000-4000-8000-{index:012}")).unwrap(),
                    ChannelId::from_random([index as u8; 10]),
                )
                .unwrap(),
            ))
            .unwrap()
    })
}

#[test]
fn a_list_longer_than_a_frame_is_paged_and_every_channel_is_listed_once() {
    let channels: Vec<Channel> = (0..1000).map(long).collect();
    let listing = || ChannelListing {
        default: Some(DefaultChannel {
            folder: absolute("/work/default"),
            coordinator: Some(DefaultCoordinator::new(
                ConversationId::new("6f1c3a52-0b7e-4d3a-9c55-2b8e1f0a9d41").unwrap(),
                true,
            )),
            place: fullest_place(),
        }),
        channels: channels.clone(),
        places: channels
            .iter()
            .map(|channel| (channel.id().clone(), fullest_place()))
            .collect(),
    };
    let mut seen = Vec::new();
    let mut after: Option<ChannelId> = None;
    let mut pages = 0;
    loop {
        let page = fitted(listed(listing(), after.as_ref(), &person()), "request");
        let wire = success("request", &page).to_wire_text().unwrap();
        assert!(wire.len() <= MAX_PAYLOAD_BYTES as usize);
        assert_eq!(page.complete, page.cursor.is_none());
        assert_eq!(
            page.channels.first().map(|c| c.channel_id == "default"),
            Some(pages == 0)
        );
        seen.extend(page.channels.iter().map(|c| c.channel_id.clone()));
        pages += 1;
        match page.cursor {
            Some(cursor) => {
                assert_eq!(Some(&cursor), seen.last());
                after = Some(ChannelId::new(&cursor).unwrap());
            }
            None => break,
        }
    }
    assert!(pages > 1);
    let expected: Vec<String> = std::iter::once("default".to_owned())
        .chain(channels.iter().map(|c| c.id().as_str().to_owned()))
        .collect();
    assert_eq!(seen, expected);
    // After the last channel, nothing more.
    let last = channels.last().unwrap().id().clone();
    let page = fitted(listed(listing(), Some(&last), &person()), "request");
    assert!(page.channels.is_empty() && page.complete);
}

fn code(message: OutgoingMessage) -> String {
    match message {
        OutgoingMessage::Response(ResponseFrame { error, .. }) => error.unwrap().code,
        OutgoingMessage::Event(_) => panic!("expected a response"),
    }
}

#[test]
fn each_refusal_has_its_own_code() {
    for (error, expected) in [
        (
            ChannelError::Folder(FolderRefusal::NotFound),
            "channel_folder_not_found",
        ),
        (
            ChannelError::Folder(FolderRefusal::NotADirectory),
            "channel_folder_not_a_directory",
        ),
        (
            ChannelError::Folder(FolderRefusal::Refused),
            "channel_folder_refused",
        ),
        (
            ChannelError::Folder(FolderRefusal::Unavailable),
            "channel_storage_unavailable",
        ),
        (ChannelError::ResourceNotFound, "channel_resource_not_found"),
        (ChannelError::LimitReached, "channel_limit_reached"),
        (ChannelError::RequestConflict, "channel_request_conflict"),
        (ChannelError::Forbidden, "forbidden"),
        (ChannelError::InvalidInput, "invalid_request"),
        (ChannelError::Unavailable, "temporarily_unavailable"),
        (ChannelError::PlaceChanged, "place_changed"),
        (ChannelError::BoxNotFound, "box_not_found"),
        (ChannelError::HoldsIssues, "channel_holds_issues"),
    ] {
        assert_eq!(code(refused("r", error)), expected);
    }
}

#[test]
fn a_channel_has_no_placement_to_change() {
    assert_eq!(
        nessa_protocol::product::generated::action_for_method("channel.setPlacement"),
        None
    );
}

#[test]
fn a_listed_channel_carries_its_place_and_its_root() {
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
        ChannelListing {
            default: None,
            channels: vec![made.clone(), stored(2, "")],
            places: [(made.id().clone(), place)].into_iter().collect(),
        },
        None,
        &person(),
    );
    let wire = serde_json::to_value(&list).unwrap();
    assert_eq!(
        wire["channels"][0]["place"],
        json!({ "version": 1, "homeBox": box_id, "twins": [{ "box": box_id, "channel": "ch_bbbbbbbbbb" }] })
    );
    assert_eq!(
        wire["channels"][0]["twinOf"],
        json!({ "gateway": "gw_mac", "channel": "default" })
    );
    assert_eq!(
        wire["channels"][1]["place"],
        json!({ "version": 0, "homeBox": null, "twins": [] })
    );
    assert_eq!(wire["channels"][1]["twinOf"], json!(null));
}

#[test]
fn a_home_or_a_root_that_is_not_one_is_refused_before_the_service() {
    let box_id = "0b9d2f3e-1c4a-4f6b-8a7d-2e5c9f1b3a40";
    let read = |value: serde_json::Value| {
        twin(
            &serde_json::from_value::<nessa_protocol::product::generated::ChannelTwin>(value)
                .unwrap(),
        )
    };
    assert!(read(json!({ "box": box_id, "channel": "ch_bbbbbbbbbb" })).is_some());
    for refused in [
        json!({ "box": box_id.to_uppercase(), "channel": "ch_bbbbbbbbbb" }),
        json!({ "box": "box", "channel": "ch_bbbbbbbbbb" }),
        json!({ "box": box_id, "channel": "default" }),
    ] {
        assert!(read(refused.clone()).is_none(), "{refused}");
    }
    let rooted = |twin_of: serde_json::Value| {
        channel_request(&params(json!({
            "requestId": "r", "name": "x", "agent": "codex", "model": "m", "twinOf": twin_of
        })))
    };
    assert_eq!(
        rooted(json!({ "gateway": "gw_mac", "channel": "default" }))
            .unwrap()
            .twin_of,
        Some(TwinOf::new("gw_mac", ChannelId::default_channel()).unwrap())
    );
    assert!(rooted(json!({ "gateway": "gw\nmac", "channel": "default" })).is_none());
    assert!(rooted(json!({ "gateway": "g".repeat(201), "channel": "default" })).is_none());
}
