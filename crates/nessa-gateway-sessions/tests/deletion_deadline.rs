use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use nessa_artifacts::application::ChatArtifacts;
use nessa_contract_sessions::methods::SessionsDelete;
use nessa_gateway_frame::testing::{connected, person, KeptEnds, StandInGate, StandInWire, Told};
use nessa_gateway_frame::{LaneSizes, Lanes, Routes, WayIn};
use nessa_gateway_frame_core::Happened;
use nessa_gateway_sessions::stand_ins::StandInDoor;
use nessa_gateway_sessions::{ChatUpkeep, Failed, NothingSetAside, Opened, UpkeepArea};
use nessa_product_values::Method;
use nessa_session_view::domain::ConversationTitle;
use serde_json::{json, Value};

const BUDGETS: &str = include_str!("../../../protocol/defaults/agent-startup-budgets.json");

struct SlowAgent(Duration);

#[async_trait]
impl ChatUpkeep for SlowAgent {
    async fn rename(&self, _: Opened, _: ConversationTitle) -> Result<bool, Failed> {
        Ok(true)
    }

    async fn archive(&self, _: Opened, _: bool) -> Result<bool, Failed> {
        Ok(true)
    }

    async fn delete(&self, _: Opened, _: ChatArtifacts) -> Result<bool, Failed> {
        tokio::time::sleep(self.0).await;
        Ok(true)
    }
}

fn longest_deletion() -> Duration {
    let budgets: Value = serde_json::from_str(BUDGETS).unwrap();
    Duration::from_millis(budgets["deletion"]["worstCaseMs"].as_u64().unwrap())
}

fn client_wait() -> Duration {
    SessionsDelete::ANSWERED_WITHIN.wait_for(&json!({}))
}

async fn deleted_after(took: Duration) -> Told {
    let area = UpkeepArea {
        set_aside: Arc::new(NothingSetAside),
        door: Arc::new(StandInDoor::default()),
        upkeep: Arc::new(SlowAgent(took)),
    };
    let way_in = WayIn::new(Routes::new().join(area.routes()), StandInWire::default());
    let request = way_in
        .request(
            "sessions.delete",
            "frame".to_owned(),
            json!({
                "sessionId": "6ba7b810-9dad-41d1-80b4-00c04fd430c8",
                "requestId": "delete",
            }),
            connected(person("person", "org")),
            Arc::new(KeptEnds::default()),
        )
        .unwrap();
    let lanes = Lanes::new(LaneSizes {
        requests: 1,
        controls: 1,
        record_reads: 1,
        upload_begins: 1,
        artifact_reads: 1,
        change_reads: 1,
        deletions: 1,
    });
    let Ok(admitted) = way_in.admit(&lanes, request) else {
        panic!("a place is free")
    };
    way_in.answer(admitted, &StandInGate::default()).await
}

#[tokio::test(start_paused = true)]
async fn spec_sessarea_015_the_longest_deletion() {
    let answered = deleted_after(longest_deletion()).await;
    assert!(matches!(answered, Told::Answer(_)), "{answered:?}");
}

#[tokio::test(start_paused = true)]
async fn spec_sessarea_015_a_deletion_without_end() {
    let refused = deleted_after(longest_deletion() * 2).await;
    let Told::Refusal(refused) = refused else {
        panic!("{refused:?}")
    };
    assert_eq!(refused.happened, Happened::Unknown);
}

#[tokio::test(start_paused = true)]
async fn spec_sessarea_015_before_the_client_gives_up() {
    let started = tokio::time::Instant::now();
    deleted_after(longest_deletion() * 2).await;
    assert!(started.elapsed() < client_wait());
}
