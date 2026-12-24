use super::*;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(in super::super) struct HeldList {
    follow: String,
    rows: BTreeMap<String, Value>,
    live: Parts,
    shared: Parts,
    pub starts: usize,
    pub frames: usize,
    pub place: Value,
}

#[derive(Default)]
struct Parts {
    of: u64,
    held: BTreeMap<u64, Value>,
}

impl Parts {
    fn take(&mut self, part: &Value) {
        let of = part["of"].as_u64().unwrap();
        if of != self.of {
            self.held.clear();
        }
        self.of = of;
        self.held
            .insert(part["part"].as_u64().unwrap(), part.clone());
    }

    fn chats(&self) -> Vec<&Value> {
        assert_eq!(self.held.len() as u64, self.of, "every part came");
        let chats = |part: &'_ Value| part["conversations"].as_array().unwrap().len();
        assert!(self
            .held
            .values()
            .all(|part| self.of == 1 || chats(part) > 0));
        self.held
            .values()
            .flat_map(|part| part["conversations"].as_array().unwrap())
            .collect()
    }
}

fn id(row: &Value) -> String {
    row["sessionId"].as_str().unwrap().to_owned()
}

impl HeldList {
    fn take(&mut self, told: &Value) -> bool {
        assert_eq!(told["event"], "follows.changed", "{told}");
        let told = &told["payload"];
        self.frames += 1;
        if told["whole"] == true {
            *self = Self {
                follow: std::mem::take(&mut self.follow),
                starts: self.starts + 1,
                frames: self.frames,
                ..Self::default()
            };
        }
        if let Some(place) = told.get("place") {
            self.place = place.clone();
        }
        let change = &told["change"];
        for row in change["rows"].as_array().into_iter().flatten() {
            self.rows.insert(id(row), row.clone());
        }
        if let Some(removed) = change["removed"].as_str() {
            self.rows.remove(removed);
        }
        if change["live"].is_object() {
            self.live.take(&change["live"]);
        }
        if change["shared"].is_object() {
            self.shared.take(&change["shared"]);
        }
        told["more"] != true
    }

    pub fn ids(&self) -> BTreeSet<String> {
        self.rows.keys().cloned().collect()
    }

    pub fn row(&self, id: &ConversationId) -> &Value {
        self.rows.get(&id.to_string()).unwrap_or(&Value::Null)
    }

    pub fn doing(&self, chat: &ConversationId) -> Value {
        let chat = chat.to_string();
        let live = self.live.chats().into_iter().find(|one| id(one) == chat);
        live.cloned().unwrap_or(json!({"running": false}))
    }

    pub fn server_now_ms(&self) -> u64 {
        self.live.held[&0]["serverNowMs"].as_u64().unwrap()
    }
}

impl Client {
    pub(in super::super) async fn follow_list(&mut self, mut what: Value) -> HeldList {
        let follow = Uuid::new_v4().to_string();
        what["followId"] = json!(follow);
        let reply = self.ask("sessions.followList", what).await;
        assert_eq!(reply["ok"], true, "{reply}");
        let mut list = HeldList {
            follow,
            ..HeldList::default()
        };
        self.list_moves(&mut list).await;
        list
    }

    pub(in super::super) async fn refused_list(&mut self) -> String {
        let asked = json!({"followId": "refused"});
        let reply = self.ask("sessions.followList", asked).await;
        assert_eq!(reply["ok"], true, "{reply}");
        refusal(&self.told("refused").await)
    }

    pub(in super::super) async fn list_moves(&mut self, list: &mut HeldList) {
        while !list.take(&self.told(&list.follow).await) {}
    }

    pub(in super::super) async fn list_until(
        &mut self,
        list: &mut HeldList,
        done: impl Fn(&HeldList) -> bool,
    ) {
        while !done(list) {
            self.list_moves(list).await;
        }
    }

    pub(in super::super) async fn list_rests(&mut self, list: &HeldList) {
        self.nothing_told(&list.follow).await;
    }

    pub(in super::super) async fn list_ends(&mut self, list: &HeldList) -> Value {
        loop {
            let told = self.told(&list.follow).await;
            if told["event"] == "follows.ended" {
                return told["payload"].clone();
            }
        }
    }
}
