use super::*;
use nessa_contract_desk::shapes::FollowsEnded;

mod agents;
mod artifact;
mod events;
mod grants;
pub(super) mod held_list;
mod issues;
mod kept_pages;
mod list;
mod turn;
mod view;
pub(in crate::product) mod workflows;

impl Client {
    async fn follow_agents(&mut self, follow: &str) -> Value {
        self.ask("agents.follow", json!({"followId": follow})).await
    }

    pub(super) async fn ask(&mut self, method: &str, params: Value) -> Value {
        let request = Uuid::new_v4().to_string();
        self.send(&request, method, params);
        self.reply(&request).await.0
    }

    pub(super) async fn told(&mut self, follow: &str) -> Value {
        loop {
            let message = self.next().await;
            if message["type"] == "event" && message["payload"]["followId"] == follow {
                return message;
            }
        }
    }

    pub(super) async fn nothing_told(&mut self, follow: &str) {
        let until = Instant::now() + QUIET;
        while let Ok(Some(message)) = timeout_at(until, self.output.recv()).await {
            let Message::Text(text) = message else {
                continue;
            };
            let message: Value = serde_json::from_str(&text).unwrap();
            assert_ne!(message["payload"]["followId"], follow, "{message}");
        }
    }
}

pub(super) fn refusal(told: &Value) -> String {
    assert_eq!(told["event"], "follows.ended", "{told}");
    let ended: FollowsEnded = serde_json::from_value(told["payload"].clone()).unwrap();
    assert!(!ended.again, "{told}");
    ended.refusal.unwrap().code
}
