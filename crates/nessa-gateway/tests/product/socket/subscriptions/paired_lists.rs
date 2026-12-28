use super::*;
use crate::conversation::application::{
    ConversationSummaries, ShareGrantChange, ShareGrantTransition, ShareGrants,
    MAX_LISTED_CONVERSATIONS,
};
use crate::conversation::domain::Creation;
use crate::conversation::domain::ShareAccess;
use nessa_session_view::domain::{
    ConversationApprovalMode, ConversationModelId, ConversationSummary,
};
use nessa_types::agents::AgentId;

pub(super) async fn stored_row(
    fixture: &SubscriptionFixture,
    at: u64,
    shared: bool,
) -> ConversationId {
    let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
    fixture
        .metadata
        .create(Conversation::new(
            id.clone(),
            Creation::new(
                nessa_auth::domain::Owner::person(
                    OrganizationId::new("organization").unwrap(),
                    PrincipalId::new("principal").unwrap(),
                ),
                PrincipalId::new("principal").unwrap(),
                "fixture".into(),
                "seed".into(),
                1,
            )
            .unwrap(),
            AgentId::CLAUDE,
            ConversationModelId::new("test").unwrap(),
            ConversationApprovalMode::Ask,
        ))
        .await
        .unwrap();
    fixture
        .metadata
        .record(
            &id,
            ConversationSummary::new(None, None, at, false).unwrap(),
            "default",
            None,
        )
        .await
        .unwrap();
    if shared {
        assert!(
            fixture
                .metadata
                .change(ShareGrantChange {
                    transition: ShareGrantTransition::Grant(ShareAccess::read()),
                    conversation_id: id.clone(),
                    principal_id: Some(PrincipalId::new("grantee-receiver").unwrap()),
                    receiver_id: Some("receiver".into()),
                    credential_id: CredentialId::new("credential").unwrap(),
                    expected_policy_revision: None,
                    initiator: caller(&fixture.session, Uuid::new_v4().to_string()),
                    at_ms: 1,
                })
                .await
                .unwrap()
                .applied
        );
    }
    id
}

async fn wait_for_watches(fixture: &SubscriptionFixture, expected: usize) {
    timeout(EXPECTED, async {
        while fixture.storage.committed_watches() != expected {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("watch ownership reaches the expected count");
}

#[tokio::test]
async fn paired_lists_filter_before_the_bound() {
    let fixture = SubscriptionFixture::new()
        .await
        .with_devices(this_device(true));
    grants(
        &fixture.authority,
        &[
            "sessions.history",
            "artifacts.read",
            "machines.read",
            "agents.read",
        ],
    );
    let shared = stored_row(&fixture, 1, true).await;
    for n in 0..=MAX_LISTED_CONVERSATIONS {
        stored_row(&fixture, 100 + n as u64, false).await;
    }
    let listed = fixture.call("sessions.list", json!({})).await;
    assert_eq!(listed["ok"], true, "{listed}");
    assert_eq!(listed["payload"]["complete"], true, "{listed}");
    assert_eq!(
        listed["payload"]["items"].as_array().unwrap().len(),
        1
    );
    assert_eq!(
        listed["payload"]["items"][0]["sessionId"],
        shared.to_string()
    );
    let observed = fixture.call("sessions.listAll", json!({})).await;
    assert_eq!(observed["ok"], true, "{observed}");
    assert_eq!(
        observed["payload"]["items"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        observed["payload"]["items"][0]["sessionId"],
        shared.to_string()
    );
    let mut client = fixture.connect();
    let list = client.follow_list(json!({})).await;
    assert_eq!(list.ids(), [shared.to_string()].into());
    client.close().await;
}

#[tokio::test]
async fn paired_lists_start_empty_without_grants() {
    let fixture = SubscriptionFixture::new()
        .await
        .with_devices(this_device(true));
    grants(
        &fixture.authority,
        &[
            "sessions.history",
            "artifacts.read",
            "machines.read",
            "agents.read",
        ],
    );
    stored_row(&fixture, 1, false).await;
    let mut client = fixture.connect();
    let list = client.follow_list(json!({})).await;
    assert!(list.ids().is_empty());
    stored_row(&fixture, 2, false).await;
    client.list_rests(&list).await;
    client.close().await;
}

#[tokio::test]
async fn paired_lists_keep_channel_ids_without_widening_their_scope() {
    use crate::conversation::application::ChannelStore;
    use crate::conversation::domain::{
        Channel, ChannelDefaults, ChannelFolder, ChannelId, ChannelName, ChannelNotes,
        ChannelParts, ChannelPath, ChannelResources,
    };
    use nessa_conversation_stores::infrastructure::{LocalChannelFolders, LocalChannelStore};

    let kept_channels = Arc::new(std::sync::OnceLock::new());
    let store_channels = kept_channels.clone();
    let fixture = SubscriptionFixture::new_with_wiring(move |private, _| {
        let channels = Arc::new(LocalChannelStore::open(&private.join("channels.sqlite3")).unwrap());
        let _ = store_channels.set(channels.clone());
        crate::conversation::application::ConversationWiring {
            channels: Some(crate::conversation::application::ChannelsWiring {
                store: channels,
                folders: Arc::new(LocalChannelFolders::new(private, None).unwrap()),
            }),
            ..Default::default()
        }
    })
    .await
    .with_devices(this_device(true));
    grants(
        &fixture.authority,
        &[
            "sessions.history",
            "artifacts.read",
            "machines.read",
            "agents.read",
        ],
    );
    let shared = stored_row(&fixture, 1, true).await;
    let hidden = stored_row(&fixture, 2, false).await;
    let private = fixture._directory.path().join("conversations");
    let channels = kept_channels.get().unwrap().clone();
    let visible_channel = ChannelId::new("ch_aaaaaaaaaa").unwrap();
    for (channel_id, conversation) in [
        (visible_channel.clone(), &shared),
        (ChannelId::new("ch_bbbbbbbbbb").unwrap(), &hidden),
    ] {
        let request = channel_id.as_str().to_owned();
        channels
            .create(
                Channel::new(
                    channel_id.clone(),
                    nessa_auth::domain::Owner::person(
                        OrganizationId::new("organization").unwrap(),
                        PrincipalId::new("principal").unwrap(),
                    ),
                    ChannelParts {
                        name: ChannelName::new("Fixture channel").unwrap(),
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
                    request,
                    1,
                )
                .unwrap(),
            )
            .await
            .unwrap();
        channels.place(conversation, &channel_id).await.unwrap();
    }
    for method in ["sessions.list", "sessions.listAll"] {
        let reply = fixture.call(method, json!({})).await;
        assert_eq!(reply["ok"], true, "{reply}");
        let rows = reply["payload"]["items"].as_array().unwrap();
        assert_eq!(rows.len(), 1, "{reply}");
        assert_eq!(rows[0]["sessionId"], shared.to_string());
        assert_eq!(rows[0]["projectId"], visible_channel.as_str());
    }
    let baseline = fixture.storage.committed_watches();
    let mut client = fixture.connect();
    let mut list = client.follow_list(json!({})).await;
    wait_for_watches(&fixture, baseline + 1).await;
    assert_eq!(list.row(&shared)["projectId"], visible_channel.as_str());
    fixture
        .metadata
        .record(
            &hidden,
            ConversationSummary::new(None, None, 30, false).unwrap(),
            "default",
            None,
        )
        .await
        .unwrap();
    client.list_rests(&list).await;
    fixture
        .metadata
        .record(
            &shared,
            ConversationSummary::new(None, None, 40, false).unwrap(),
            "default",
            None,
        )
        .await
        .unwrap();
    client.list_moves(&mut list).await;
    assert_eq!(list.ids(), [shared.to_string()].into());
    assert_eq!(list.row(&shared)["projectId"], visible_channel.as_str());
    assert_eq!(list.row(&shared)["updatedAtMs"], 40);
    client.close().await;
}

#[tokio::test]
async fn a_long_paired_list_ignores_ungranted_wakes() {
    let fixture = SubscriptionFixture::new()
        .await
        .with_devices(this_device(true));
    grants(
        &fixture.authority,
        &[
            "sessions.history",
            "artifacts.read",
            "machines.read",
            "agents.read",
        ],
    );
    let oldest = stored_row(&fixture, 1, true).await;
    for n in 0..=MAX_LISTED_CONVERSATIONS {
        stored_row(&fixture, 2 + n as u64, true).await;
    }
    let mut client = fixture.connect();
    let mut list = client.follow_list(json!({})).await;
    assert_eq!(list.ids().len(), MAX_LISTED_CONVERSATIONS + 2);
    stored_row(&fixture, 1000, false).await;
    client.list_rests(&list).await;
    fixture
        .metadata
        .record(
            &oldest,
            ConversationSummary::new(None, None, 1, true).unwrap(),
            "default",
            None,
        )
        .await
        .unwrap();
    client.list_moves(&mut list).await;
    assert_eq!(list.ids().len(), MAX_LISTED_CONVERSATIONS + 1);
    assert!(!list.ids().contains(&oldest.to_string()));
    assert_eq!(list.starts, 1);
    client.close().await;
}

#[tokio::test]
async fn a_paired_list_asks_for_access_again_after_waiting_for_its_turn() {
    let fixture = SubscriptionFixture::new()
        .await
        .with_devices(this_device(true));
    grants(&fixture.authority, &["sessions.history"]);
    stored_row(&fixture, 1, true).await;
    let before = fixture.storage.committed_watches();
    let requests = fixture.state.admission.requests().clone();
    let permits = requests.available_permits();
    let held = requests.clone().acquire_many_owned(permits as u32);
    let held = held.await.unwrap();
    let left = fixture.connect();
    left.send("list", "sessions.followList", json!({"followId": "left"}));
    let mut client = fixture.connect();
    let asked = json!({"followId": "list"});
    let reply = client.ask("sessions.followList", asked).await;
    assert_eq!(reply["ok"], true, "{reply}");
    left.close().await;
    client.nothing_told("list").await;
    grants(&fixture.authority, &["machines.read"]);
    drop(held);
    let told = client.told("list").await;
    assert_eq!(told["event"], "follows.ended", "{told}");
    assert_eq!(told["payload"]["refusal"]["code"], "not_allowed", "{told}");
    client.close().await;
    wait_for_watches(&fixture, before).await;
    assert_eq!(requests.available_permits(), permits);
}

struct RefusedListRead(AccessDenial);
impl ConversationAccessPolicyEvaluator for RefusedListRead {
    fn evaluate(&self, ask: &AccessAsk<'_>) -> AccessDecision {
        if ask.action == AccessAction::Read {
            AccessDecision::Deny(self.0.clone())
        } else {
            crate::conversation_test_support::access_policy_ref().evaluate(ask)
        }
    }
}

#[tokio::test]
async fn a_paired_list_uses_the_configured_read_policy() {
    for denial in [AccessDenial::NotPermitted, AccessDenial::Unavailable] {
        let fixture = SubscriptionFixture::new()
            .await
            .with_devices_asking(this_device(true), Arc::new(RefusedListRead(denial)));
        grants(
            &fixture.authority,
            &[
                "sessions.history",
                "artifacts.read",
                "machines.read",
                "agents.read",
            ],
        );
        stored_row(&fixture, 1, true).await;
        for method in ["sessions.list", "sessions.listAll"] {
            let reply = fixture.call(method, json!({})).await;
            assert_eq!(reply["ok"], false, "{reply}");
            assert!(reply.get("payload").is_none(), "{reply}");
        }
        let held = fixture.storage.committed_watches();
        let mut client = fixture.connect();
        let asked = json!({"followId": "list"});
        let reply = client.ask("sessions.followList", asked).await;
        assert_eq!(reply["ok"], true, "{reply}");
        let told = client.told("list").await;
        assert_eq!(told["event"], "follows.ended", "{told}");
        wait_for_watches(&fixture, held).await;
        client.close().await;
    }
}

#[tokio::test]
async fn a_paired_list_observation_keeps_its_scoped_cursor() {
    let fixture = SubscriptionFixture::new()
        .await
        .with_devices(this_device(true));
    grants(
        &fixture.authority,
        &[
            "sessions.history",
            "artifacts.read",
            "machines.read",
            "agents.read",
        ],
    );
    let mut expected = std::collections::HashSet::new();
    for at in 0..=nessa_sync::replication::catalogue::MAX_CATALOGUE_ENTRIES {
        expected.insert(stored_row(&fixture, at as u64, true).await.to_string());
    }
    let first = fixture.call("sessions.listAll", json!({})).await;
    assert_eq!(first["ok"], true, "{first}");
    assert_eq!(first["payload"]["complete"], false, "{first}");
    let cursor = first["payload"]["next"].clone();
    let rows = first["payload"]["items"].as_array().unwrap();
    assert_eq!(
        rows.len(),
        nessa_sync::replication::catalogue::MAX_CATALOGUE_ENTRIES
    );
    for row in rows {
        assert!(expected.remove(row["sessionId"].as_str().unwrap()));
    }
    stored_row(&fixture, 1000, false).await;
    let last = fixture
        .call("sessions.listAll", json!({"after": cursor}))
        .await;
    assert_eq!(last["ok"], true, "{last}");
    assert_eq!(last["payload"]["complete"], true, "{last}");
    assert!(last["payload"].get("next").is_none());
    let rows = last["payload"]["items"].as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert!(expected.remove(rows[0]["sessionId"].as_str().unwrap()));
    assert!(expected.is_empty());
}

#[tokio::test]
async fn a_paired_list_admits_its_scope_before_service_availability() {
    for (owner, expected) in [("grantor", "not_allowed"), ("principal", "not_supported")] {
        let mut fixture = SubscriptionFixture::new()
            .await
            .with_devices(Devices::new(&[("credential", "receiver", owner, true)]));
        grants(
            &fixture.authority,
            &[
                "sessions.history",
                "artifacts.read",
                "machines.read",
                "agents.read",
            ],
        );
        fixture.state.conversation.service = None;
        for method in ["sessions.list", "sessions.listAll"] {
            let reply = fixture.call(method, json!({})).await;
            assert_eq!(reply["error"]["code"], expected, "{method}: {reply}");
            assert!(reply.get("payload").is_none(), "{reply}");
        }
    }
}

#[path = "paired_lists/stress.rs"]
mod stress;

#[tokio::test]
async fn a_paired_list_ends_with_storage_failure_after_its_initial_read() {
    use nessa_data::local::rusqlite::Connection;
    use nessa_session_view::domain::ConversationPreview;
    let fixture = SubscriptionFixture::new()
        .await
        .with_devices(this_device(true));
    grants(
        &fixture.authority,
        &[
            "sessions.history",
            "artifacts.read",
            "machines.read",
            "agents.read",
        ],
    );
    let shared = stored_row(&fixture, 1, true).await;
    let watch_baseline = fixture.storage.committed_watches();
    let mut client = fixture.connect();
    let list = client.follow_list(json!({})).await;
    assert_eq!(list.ids(), [shared.to_string()].into());
    wait_for_watches(&fixture, watch_baseline + 1).await;
    let path = fixture
        ._directory
        .path()
        .join("conversations/metadata.sqlite3");
    let external = Connection::open(path.with_extension("grants.sqlite3")).unwrap();
    external.execute("ALTER TABLE share_grant_changes RENAME COLUMN revision TO intentionally_unreadable_revision", []).unwrap();
    assert!(external
        .query_row("SELECT MAX(revision) FROM share_grant_changes", [], |row| {
            row.get::<_, i64>(0)
        })
        .is_err());
    fixture
        .metadata
        .record(
            &shared,
            ConversationSummary::new(
                None,
                Some(ConversationPreview::new("durable-after-fault").unwrap()),
                2,
                false,
            )
            .unwrap(),
            "default",
            None,
        )
        .await
        .unwrap();
    let metadata = Connection::open(&path).unwrap();
    let preview: String = metadata
        .query_row(
            "SELECT preview FROM summaries WHERE conversation_id = ?1",
            [shared.to_string()],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(preview, "durable-after-fault");
    let ended = client.list_ends(&list).await;
    assert_eq!(ended["again"], true, "{ended}");
    assert_eq!(ended["refusal"]["code"], "unavailable", "{ended}");
    wait_for_watches(&fixture, watch_baseline).await;
    let health = client.ask("gateway.getHealth", json!({})).await;
    assert_eq!(health["type"], "res", "the connection stays");
    client.close().await;
}
