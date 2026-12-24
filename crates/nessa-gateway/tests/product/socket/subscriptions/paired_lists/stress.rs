//! Seeded paired catalogue histories, with the mock agent and actual socket,
//! service and metadata store (L13). Canonical browser/stress wiring remains a
//! separate gate owned by the shared verification harness.
use super::*;
use crate::conversation::application::ConversationCatalogue;
use crate::product::socket::tests::subscriptions::following::held_list::HeldList;
use std::collections::BTreeSet;
use std::io::Write;
use std::time::Instant;

#[path = "settlement.rs"]
mod settlement;

fn reply_settled(list: &HeldList, main: &ConversationId, reply: &str) -> bool {
    list.doing(main)["running"] == false && list.row(main)["preview"] == reply
}

#[derive(Clone, Copy, Debug)]
enum Step {
    Hidden,
    Replace,
    Revoke,
    Archive,
    Turn,
    Reconnect,
}

/// Test-only progress remains visible if libtest never receives a completed
/// result. Static labels and ordinals reveal no conversation or credential data.
struct Progress {
    seed: u64,
    started: Instant,
}

impl Progress {
    fn new(seed: u64) -> Self {
        Self {
            seed,
            started: Instant::now(),
        }
    }

    fn at(&self, phase: &'static str, ordinal: usize) {
        // eprintln! is captured until the test returns; this write preserves
        // the last phase when the enclosing CI step reaches its limit.
        let _ = writeln!(
            std::io::stderr().lock(),
            "paired_catalogue seed={} phase={phase} ordinal={ordinal} elapsed_ms={}",
            self.seed,
            self.started.elapsed().as_millis(),
        );
    }
}

/// A replayable permutation; every cycle exercises every transition.
fn plan(seed: &mut u64) -> [Step; 6] {
    let mut steps = [
        Step::Hidden,
        Step::Replace,
        Step::Revoke,
        Step::Archive,
        Step::Turn,
        Step::Reconnect,
    ];
    for index in (1..steps.len()).rev() {
        *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        steps.swap(index, ((*seed >> 32) as usize) % (index + 1));
    }
    steps
}

/// This fixture's main row is newer than the zero-time synthetic grant rows.
/// Their IDs define the remaining order independently of the listing query.
struct ExpectedCatalogue {
    main: String,
    active: BTreeSet<String>,
}

impl ExpectedCatalogue {
    fn check(&self, list: &Value) {
        let expected: Vec<_> = std::iter::once(self.main.as_str())
            .chain(
                self.active
                    .iter()
                    .map(String::as_str)
                    .filter(|id| *id != self.main),
            )
            .take(MAX_LISTED_CONVERSATIONS)
            .collect();
        let actual: Vec<_> = list["conversations"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row["sessionId"].as_str().unwrap())
            .collect();
        // The wire budget may shorten the service's bounded list again. Its
        // rows must still be a nonempty prefix of the independent ordering.
        assert!(!actual.is_empty());
        assert!(actual.len() <= expected.len());
        assert_eq!(
            actual,
            expected[..actual.len()],
            "grant-scoped rows in summary order"
        );
        assert_eq!(list["complete"], actual.len() == self.active.len());
    }

    async fn shown(&self, client: &mut Client, list: &mut HeldList) {
        client
            .list_until(list, |list| list.ids() == self.active)
            .await;
    }
}

async fn grant(
    fixture: &SubscriptionFixture,
    conversation: &ConversationId,
    receiver: &str,
    held: bool,
) {
    let changed = fixture
        .metadata
        .change(ShareGrantChange {
            transition: if held {
                ShareGrantTransition::Grant(ShareAccess::read())
            } else {
                ShareGrantTransition::Revoke
            },
            conversation_id: conversation.clone(),
            principal_id: Some(PrincipalId::new("grantee-receiver").unwrap()),
            receiver_id: Some(receiver.into()),
            credential_id: CredentialId::new(if receiver == "receiver" {
                "credential"
            } else {
                receiver
            })
            .unwrap(),
            expected_policy_revision: None,
            initiator: caller(&fixture.session, Uuid::new_v4().to_string()),
            at_ms: 1,
        })
        .await
        .unwrap();
    assert!(changed.applied);
}

async fn head(fixture: &SubscriptionFixture) -> u64 {
    fixture
        .metadata
        .head(
            &nessa_auth::domain::Owner::person(
                OrganizationId::new("organization").unwrap().clone(),
                PrincipalId::new("principal").unwrap().clone(),
            ),
            &crate::conversation::application::Reader::PairedDevice {
                receiver_id: "receiver".into(),
            },
        )
        .await
        .unwrap()
        .revision
}

async fn run(seed: u64, cycles: usize) {
    let progress = Progress::new(seed);
    progress.at("fixture_start", 0);
    let fixture = SubscriptionFixture::new().await;
    progress.at("fixture_created", 0);
    fixture.turn(&format!("seed-{seed}-bootstrap")).await;
    fixture.settled_read(1).await;
    progress.at("bootstrap_settled", 0);
    let (owner, authority) = super::super::fixture(MembershipRole::Member);
    grants(
        &authority,
        &nessa_types::permissions::work_and(&["machines.read", "agents.read"]),
    );
    let owner = owner.with_conversations(fixture.service.clone());
    let owner_session = authenticate(&owner).await;

    let fixture = fixture.with_devices(this_device(true));
    grants(
        &fixture.authority,
        &[
            "sessions.history",
            "artifacts.read",
            "machines.read",
            "agents.read",
        ],
    );
    fixture
        .grant_to(ShareGrantTransition::Grant(ShareAccess::read()))
        .await;
    let mut expected = ExpectedCatalogue {
        main: fixture.id.to_string(),
        active: BTreeSet::from([fixture.id.to_string()]),
    };
    for index in 0..=MAX_LISTED_CONVERSATIONS {
        expected
            .active
            .insert(stored_row(&fixture, 0, true).await.to_string());
        if index % 100 == 0 {
            progress.at("granted_rows", index + 1);
        }
    }
    // More newer hidden rows than the bound: filtering after LIMIT cannot
    // construct the oracle's first page.
    let mut hidden = None;
    for index in 0..=MAX_LISTED_CONVERSATIONS {
        hidden = Some(stored_row(&fixture, 2_000_000_000_000, false).await);
        if index % 100 == 0 {
            progress.at("hidden_rows", index + 1);
        }
    }
    let hidden = hidden.unwrap();
    let omitted: Vec<_> = expected
        .active
        .iter()
        .filter(|id| **id != expected.main)
        .rev()
        .take(2)
        .map(|id| ConversationId::new(id).unwrap())
        .collect();
    let (moving, archived) = (&omitted[0], &omitted[1]);
    let watches = fixture.storage.committed_watches();
    let mut client = fixture.connect();
    progress.at("subscription_start", 0);
    let mut list = client.follow_list(json!({})).await;
    assert_eq!(list.ids(), expected.active);
    progress.at("subscription_open", 0);

    let mut random = seed;
    for cycle in 0..cycles {
        for (index, step) in plan(&mut random).into_iter().enumerate() {
            eprintln!("paired catalogue seed={seed} cycle={cycle} step={index} {step:?}");
            progress.at("step_start", cycle * 6 + index);
            match step {
                Step::Hidden => {
                    fixture
                        .metadata
                        .record(
                            &hidden,
                            ConversationSummary::new(
                                None,
                                None,
                                3_000_000_000_000 + cycle as u64,
                                false,
                            )
                            .unwrap(),
                            "default",
                            None,
                        )
                        .await
                        .unwrap();
                    client.list_rests(&list).await;
                }
                Step::Replace => {
                    grant(&fixture, moving, "receiver", false).await;
                    assert!(fixture
                        .metadata
                        .held_grant(moving, "receiver")
                        .await
                        .unwrap()
                        .is_none());
                    grant(&fixture, moving, "receiver-two", true).await;
                    assert!(fixture
                        .metadata
                        .held_grant(moving, "receiver-two")
                        .await
                        .unwrap()
                        .is_some());
                    expected.active.remove(&moving.to_string());
                    expected.shown(&mut client, &mut list).await;
                    let removed_at = head(&fixture).await;
                    grant(&fixture, moving, "receiver-two", false).await;
                    assert!(fixture
                        .metadata
                        .held_grant(moving, "receiver-two")
                        .await
                        .unwrap()
                        .is_none());
                    grant(&fixture, moving, "receiver-three", true).await;
                    assert!(fixture
                        .metadata
                        .held_grant(moving, "receiver-three")
                        .await
                        .unwrap()
                        .is_some());
                    assert_eq!(head(&fixture).await, removed_at, "R1 cannot follow R2→R3");
                    client.list_rests(&list).await;
                    grant(&fixture, moving, "receiver-three", false).await;
                    assert!(fixture
                        .metadata
                        .held_grant(moving, "receiver-three")
                        .await
                        .unwrap()
                        .is_none());
                    grant(&fixture, moving, "receiver", true).await;
                    expected.active.insert(moving.to_string());
                    expected.shown(&mut client, &mut list).await;
                }
                Step::Revoke => {
                    grant(&fixture, moving, "receiver", false).await;
                    expected.active.remove(&moving.to_string());
                    expected.shown(&mut client, &mut list).await;
                    grant(&fixture, moving, "receiver", true).await;
                    expected.active.insert(moving.to_string());
                    expected.shown(&mut client, &mut list).await;
                }
                Step::Archive => {
                    for is_archived in [true, false] {
                        fixture
                            .metadata
                            .record(
                                archived,
                                ConversationSummary::new(None, None, 0, is_archived).unwrap(),
                                "default",
                                None,
                            )
                            .await
                            .unwrap();
                        if is_archived {
                            expected.active.remove(&archived.to_string());
                        } else {
                            expected.active.insert(archived.to_string());
                        }
                        expected.shown(&mut client, &mut list).await;
                    }
                }
                Step::Turn => {
                    let execution = format!("seed-{seed}-cycle-{cycle}");
                    let (release, gate) = tokio::sync::oneshot::channel();
                    *fixture.provider.execution_gate.lock().unwrap() = Some(gate);
                    let request = RequestFrame::new(
                        &format!("send-{execution}"),
                        "sessions.send",
                        &json!({
                            "sessionId": fixture.id.to_string(),
                            "requestId": format!("send-{execution}"),
                            "turnId": execution,
                            "text": format!("question {execution}"),
                            "attachments": [], "files": [],
                        }),
                    )
                    .unwrap();
                    let OutgoingMessage::Response(answer) =
                        dispatch(&owner, &owner_session, request).await
                    else {
                        panic!("a turn response")
                    };
                    assert_eq!(serde_json::to_value(answer).unwrap()["ok"], true);
                    progress.at("turn_dispatched", cycle);
                    fixture.provider.execution_started.notified().await;
                    progress.at("turn_started", cycle);
                    client
                        .list_until(&mut list, |list| list.doing(&fixture.id)["running"] == true)
                        .await;
                    progress.at("turn_running_seen", cycle);
                    release.send(()).unwrap();
                    fixture.turn_settled(&execution).await;
                    progress.at("turn_transcript_settled", cycle);
                    let reply = format!("Response: question {execution}");
                    client
                        .list_until(&mut list, |list| reply_settled(list, &fixture.id, &reply))
                        .await;
                    assert_eq!(list.ids(), expected.active);
                    progress.at("turn_summary_settled", cycle);
                }
                Step::Reconnect => {
                    client.close().await;
                    wait_for_watches(&fixture, watches).await;
                    client = fixture.connect();
                    let on = client.follow_list(json!({"after": list.place})).await;
                    assert_eq!(on.starts, 0, "it goes on from its place");
                    list = client.follow_list(json!({})).await;
                    assert_eq!(list.ids(), expected.active);
                }
            }
            let listed = fixture.call("sessions.list", json!({})).await;
            assert_eq!(listed["ok"], true, "{listed}");
            expected.check(&listed["payload"]);
            progress.at("step_checked", cycle * 6 + index);
        }
        progress.at("observation_start", cycle);
        let mut pages = 0;
        let mut actual = BTreeSet::new();
        let mut cursor = None;
        loop {
            let params = cursor
                .as_ref()
                .map_or_else(|| json!({}), |cursor| json!({"cursor": cursor}));
            let observed = fixture.call("sessions.listAll", params).await;
            assert_eq!(observed["ok"], true, "{observed}");
            let page = &observed["payload"];
            pages += 1;
            progress.at("observation_page", pages);
            for row in page["conversations"].as_array().unwrap() {
                let id = row["sessionId"].as_str().unwrap().to_owned();
                assert!(expected.active.contains(&id), "no hidden row in a page");
                assert!(actual.insert(id), "a granted row appears only once");
            }
            if page["complete"] == true {
                assert!(page.get("cursor").is_none(), "{page}");
                break;
            }
            let next = page.get("cursor").expect("a cursor for an incomplete page");
            assert_ne!(Some(next), cursor.as_ref(), "the cursor advances");
            cursor = Some(next.clone());
        }
        assert_eq!(
            actual, expected.active,
            "the existing observation cursor scope"
        );
    }
    progress.at("close_start", cycles);
    client.close().await;
    wait_for_watches(&fixture, watches).await;
    progress.at("watches_released", cycles);
    assert_eq!(
        fixture.state.admission.requests().available_permits(),
        fixture.state.limits.requests()
    );
    assert_eq!(
        fixture.provider.executions.lock().unwrap().len(),
        cycles + 1
    );
    assert_eq!(fixture.provider.open_calls.load(Ordering::SeqCst), 1);
    progress.at("seed_assertions_complete", cycles);
}

#[tokio::test]
async fn paired_catalogue_seeded_mock_agent_stress_seed_1() {
    run(1, 1).await;
    Progress::new(1).at("test_body_complete", 1);
}

// Each seed owns a fresh fixture. Let the existing libtest scheduler run these
// independently instead of holding later seeds behind an unrelated setup.
#[tokio::test]
async fn paired_catalogue_seeded_mock_agent_stress_seed_7() {
    run(7, 1).await;
    Progress::new(7).at("test_body_complete", 1);
}

#[tokio::test]
async fn paired_catalogue_seeded_mock_agent_stress_seed_41() {
    run(41, 1).await;
    Progress::new(41).at("test_body_complete", 1);
}

#[tokio::test]
async fn paired_catalogue_seeded_mock_agent_stress_under_load() {
    run(211, 8).await;
    Progress::new(211).at("test_body_complete", 8);
}
