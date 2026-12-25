use super::*;
use nessa_agent_domain::agent_execution::executions::MessageChunk;
use nessa_agent_ports::agent_execution::executions::ExecutionUpdate;

impl Client {
    async fn follow_turn(&mut self, id: &ConversationId, turn: &str) -> String {
        let follow = Uuid::new_v4().to_string();
        let asked = json!({"followId": follow, "sessionId": id.to_string(), "turnId": turn});
        let answer = self.ask("turns.followView", asked).await;
        assert_eq!(answer["ok"], true, "{answer}");
        follow
    }

    async fn ends(&mut self, follow: &str) -> Vec<Value> {
        let told = self.until(follow, |told| {
            assert_eq!(told["event"], "follows.changed", "{told}");
            told["payload"]["change"]["state"] == "ended" && told["payload"]["more"] != true
        });
        told.await
    }
}

fn answer(told: &[Value]) -> (Value, String) {
    let ended = told
        .iter()
        .filter(|told| told["payload"]["change"]["state"] == "ended");
    let text = ended.map(|told| told["payload"]["change"]["text"].as_str().unwrap());
    let last = &told.last().unwrap()["payload"]["change"];
    (
        json!({"turnId": last["turnId"], "outcome": last["outcome"]}),
        text.collect(),
    )
}

#[tokio::test]
async fn spec_answer_001_a_turn_is_followed_to_its_end_and_told_no_more() {
    let fixture = SubscriptionFixture::new().await;
    let mut client = fixture.connect();
    fixture.turn("first").await;
    let follow = client.follow_turn(&fixture.id, "first").await;
    let told = client.ends(&follow).await;
    assert_eq!(told[0]["payload"]["whole"], true);
    let (end, text) = answer(&told);
    assert_eq!(end, json!({"turnId": "first", "outcome": "completed"}));
    assert_eq!(text, "Response: question first");
    fixture.turn("second").await;
    fixture.turn_settled("second").await;
    client.nothing_told(&follow).await;

    let again = client.follow_turn(&fixture.id, "first").await;
    let at_once = client.told(&again).await;
    assert_eq!(at_once["payload"]["change"]["text"], text, "{at_once}");
    client.close().await;
}

#[tokio::test]
async fn spec_answer_003_a_long_answer_comes_whole_in_more_than_one_frame() {
    let fixture = SubscriptionFixture::new().await;
    let long = "a \"long\" answer\n".repeat(10_000);
    fixture
        .provider
        .execution_updates
        .lock()
        .unwrap()
        .push(ExecutionUpdate::Message(MessageChunk::text(long.clone())));
    fixture.turn("long").await;
    let mut client = fixture.connect();
    let follow = client.follow_turn(&fixture.id, "long").await;
    let told = client.ends(&follow).await;
    assert!(told.len() > 2);
    assert_eq!(answer(&told).1, format!("{long}Response: question long"));
    client.close().await;
}

#[tokio::test]
async fn spec_answer_001_no_such_turn_and_no_such_chat_end_the_follow() {
    let fixture = SubscriptionFixture::new().await;
    let mut client = fixture.connect();
    let follow = client.follow_turn(&fixture.id, "never-sent").await;
    assert_eq!(refusal(&client.told(&follow).await), "turn_not_found");
    let nowhere = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
    let follow = client.follow_turn(&nowhere, "never-sent").await;
    assert_eq!(refusal(&client.told(&follow).await), "session_not_found");
    client.close().await;
}

#[tokio::test]
async fn spec_answer_005_a_follow_ends_when_reading_is_taken_away() {
    let fixture = SubscriptionFixture::new().await;
    fixture.turn("first").await;
    fixture.turn_settled("first").await;
    let mut client = fixture.connect();
    let follow = client.follow_turn(&fixture.id, "first").await;
    client.ends(&follow).await;
    grants(&fixture.authority, &["machines.read", "agents.read"]);
    let mut again = fixture.connect();
    let asked = json!({
        "followId": "f", "sessionId": fixture.id.to_string(), "turnId": "first"
    });
    let refused = again.ask("turns.followView", asked).await;
    let code = match refused["ok"] == true {
        true => refusal(&again.told("f").await),
        false => refused["error"]["code"].as_str().unwrap().to_owned(),
    };
    assert_eq!(code, "not_allowed");
    let ended = timeout(
        Duration::from_millis(nessa_product_values::limits::FOLLOW_ASK_AGAIN_MS * 2),
        async {
            loop {
                if let Some(told) = client.within(EXPECTED).await {
                    if has_ended(&told) {
                        return told;
                    }
                }
            }
        },
    );
    assert_eq!(refusal(&ended.await.unwrap()), "not_allowed");
}
