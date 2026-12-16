use super::github_source::{changed_page, identity};
use super::provider::{project, scope, Batch, ContentSchema};
use crate::github::domain::{parse_rfc3339, GithubReadKind};
use jsonschema::Validator;
use nessa_issues::application::RepoIdentity;
use serde_json::{json, Value};
use std::fmt::Write;
use uuid::Uuid;

struct Github {
    repo: RepoIdentity,
    entries: Vec<Value>,
    server_time: i64,
}

struct Wire {
    classification: &'static str,
    frame: Validator,
    content: ContentSchema,
}

impl Wire {
    fn new() -> Self {
        let (frame, content) = super::provider::schemas().unwrap();
        Self {
            classification: "localOnly",
            frame,
            content,
        }
    }

    fn call(&self, github: &Github, op: &str, body: Value) -> Value {
        let request = json!({"v":1,"direction":"request","id":Uuid::new_v4().to_string(),"op":op,"body":body});
        assert!(self.frame.is_valid(&request));
        let reply = match github.answer(op, &request["body"], self) {
            Ok(body) => {
                json!({"v":1,"direction":"reply","op":op,"id":request["id"],"classification":self.classification,"body":body})
            }
            Err(code) => json!({"v":1,"direction":"failure","id":request["id"],"code":code}),
        };
        assert!(self.frame.is_valid(&reply), "invalid synthetic {op} reply");
        reply
    }

    fn changed(&self, github: &Github, cursor: Value) -> Value {
        let opened = self.call(github, "open", json!({"scope":scope(&github.repo)}));
        assert_eq!(opened["body"]["capabilities"], json!(["read", "poll"]));
        self.call(github, "changed", json!({"cursor":cursor}))
    }

    fn read(&self, github: &Github, descriptor: &Value) -> Value {
        let request = read_request(descriptor);
        assert_eq!(
            self.call(
                github,
                "visible",
                json!({"handle":request["handle"],"version":request["version"]})
            )["body"],
            json!({})
        );
        let reply = self.call(github, "read", request);
        let encoded = reply["body"]["data"].as_str().unwrap();
        assert!(encoded.is_ascii());
        let bytes: Vec<_> = (0..encoded.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&encoded[i..i + 2], 16).unwrap())
            .collect();
        let issue = serde_json::from_slice(&bytes).unwrap();
        assert!(self.content.is_valid(&issue));
        issue
    }
}

type Answer = Result<Value, &'static str>;

impl Github {
    fn answer(&self, op: &str, body: &Value, wire: &Wire) -> Answer {
        match op {
            "open" if body["scope"] == scope(&self.repo) => {
                Ok(json!({"capabilities":["read","poll"]}))
            }
            "open" => Err("revoked"),
            "changed" => self.page(&body["cursor"], wire),
            "visible" | "read" => {
                let raw = self
                    .entries
                    .iter()
                    .find(|entry| entry["node_id"] == body["handle"])
                    .ok_or("revoked")?;
                let page =
                    changed_page(std::slice::from_ref(raw), 1, None).map_err(|_| "unavailable")?;
                let (descriptor, content) = project(
                    &self.repo,
                    raw,
                    page.issues.first().ok_or("revoked")?,
                    &[],
                    &wire.content,
                    None,
                )?;
                if descriptor["version"] != body["version"] {
                    return Err("conflict");
                }
                if op == "visible" {
                    return Ok(json!({}));
                }
                if !body["continuation"].is_null() {
                    return Err("cursorExpired");
                }
                let mut data = String::new();
                for byte in content.to_string().bytes() {
                    write!(data, "{byte:02x}").unwrap();
                }
                Ok(json!({"data":data,"next":null}))
            }
            _ => Err("unsupported"),
        }
    }

    fn page(&self, cursor: &Value, wire: &Wire) -> Answer {
        let mut batch = Batch::resume(&self.repo, cursor, self.server_time, &[])?;
        let size = GithubReadKind::MIN_PER_PAGE;
        let filtered: Vec<_> = self
            .entries
            .iter()
            .filter(|raw| {
                batch.scan.since.is_none_or(|since| {
                    raw["updated_at"]
                        .as_str()
                        .and_then(parse_rfc3339)
                        .is_none_or(|at| at >= since)
                })
            })
            .cloned()
            .collect();
        loop {
            let rows = &filtered[batch.scan.offset as usize..];
            let rows = &rows[..rows.len().min(size as usize)];
            if let Some(page) = batch.push(
                &self.repo,
                rows,
                &Default::default(),
                size,
                &wire.content,
                None,
            )? {
                return Ok(page);
            }
        }
    }
}

fn issue(number: u64) -> Value {
    json!({"number":number,"node_id":format!("I_synthetic-{number}"),"state":"open","state_reason":null,
        "project_status":"Ready for QA","labels":[{"name":"Needs review"},{"name":"feature-α"}],
        "title":"Synthetic","body":null,"updated_at":"2026-11-29T22:11:29Z"})
}

fn repository(entries: Vec<Value>) -> Github {
    Github {
        repo: identity(&json!({"id":42,"full_name":"before/demo"})).unwrap(),
        entries,
        server_time: parse_rfc3339("2026-11-29T22:16:29Z").unwrap(),
    }
}

fn read_request(descriptor: &Value) -> Value {
    json!({"handle":descriptor["handle"],"version":descriptor["version"],"continuation":null})
}

#[test]
fn spec_provider_009_github_address() {
    let wire = Wire::new();
    let mut older = issue(7);
    older["updated_at"] = json!("2026-11-29T22:11:28Z");
    let github = repository(vec![older.clone()]);
    let first = wire.changed(&github, Value::Null);
    let before = &first["body"]["changes"][0];
    assert_eq!(before["address"]["item"], "before/demo#7");
    let old = wire.read(&github, before);
    let cursor = first["body"]["cursor"].clone();
    assert_eq!(
        wire.changed(&github, cursor.clone())["body"]["changes"],
        json!([])
    );
    drop(github);
    let mut github = repository(vec![older]);
    github.repo = identity(&json!({"id":42,"full_name":"after/renamed"})).unwrap();
    assert_eq!(wire.changed(&github, cursor)["code"], "cursorExpired");
    let refreshed = wire.changed(&github, Value::Null);
    let renamed = &refreshed["body"]["changes"][0];
    assert_eq!(renamed["address"]["item"], "after/renamed#7");
    assert_eq!(renamed["handle"], before["handle"]);
    assert_ne!(renamed["version"], before["version"]);
    github.entries[0]["number"] = json!(19);
    let page = wire.changed(&github, Value::Null);
    let moved = &page["body"]["changes"][0];
    assert_eq!(moved["address"]["scope"], before["address"]["scope"]);
    assert_eq!(moved["address"]["item"], "after/renamed#19");
    assert_eq!(moved["handle"], before["handle"]);
    assert_ne!(moved["version"], renamed["version"]);
    assert_eq!(wire.read(&github, moved), old);
    assert_eq!(
        wire.call(&github, "read", read_request(renamed))["code"],
        "conflict"
    );
    github.entries[0] = issue(19);
    let reused = wire.changed(&github, Value::Null);
    let replacement = &reused["body"]["changes"][0];
    assert_eq!(replacement["address"], moved["address"]);
    assert_ne!(replacement["handle"], moved["handle"]);
    assert_eq!(
        wire.call(&github, "read", read_request(moved))["code"],
        "revoked"
    );
}

#[test]
fn spec_provider_009_github_state() {
    let wire = Wire::new();
    for (state, reason, expected) in [
        ("open", Value::Null, "todo"),
        ("open", json!("reopened"), "todo"),
        ("closed", json!("completed"), "done"),
        ("closed", json!("not_planned"), "canceled"),
    ] {
        let mut raw = issue(9);
        raw["state"] = json!(state);
        raw["state_reason"] = reason.clone();
        raw["ignored_field"] = json!("synthetic-private-diagnostic");
        let mut github = repository(vec![raw]);
        let page = wire.changed(&github, Value::Null);
        let descriptor = &page["body"]["changes"][0];
        let content = wire.read(&github, descriptor);
        assert_eq!(content["body"], "");
        assert!(!content.to_string().contains("synthetic-private-diagnostic"));
        let workflow = &content["workflow"];
        assert_eq!(workflow["state"], expected);
        assert_eq!(workflow["labels"], json!(["Needs review", "feature-α"]));
        let native: Value = serde_json::from_str(workflow["native"].as_str().unwrap()).unwrap();
        assert_eq!(
            native,
            json!({"state":state,"reason":reason,"projectStatus":"Ready for QA"})
        );
        github.entries[0]["labels"] = json!([]);
        assert_eq!(
            wire.call(&github, "read", read_request(descriptor))["code"],
            "conflict"
        );
    }
}

fn history() -> Vec<Value> {
    let mut entries: Vec<_> = (1..=6).map(issue).collect();
    entries[0]["updated_at"] = json!("2026-11-29T22:11:28Z");
    entries[4]["pull_request"] = json!({});
    entries
}

#[test]
fn spec_provider_009_github_resume() {
    let wire = Wire::new();
    let github = repository(history());
    let first = wire.changed(&github, Value::Null);
    assert_eq!(first["body"]["more"], false);
    assert_eq!(first["body"]["changes"].as_array().unwrap().len(), 5);
    assert_eq!(first["body"]["changes"][4]["handle"], "I_synthetic-6");
    let cursor = first["body"]["cursor"].clone();
    drop(github);
    let mut restarted = repository(history());
    let replay = wire.changed(&restarted, Value::Null);
    assert_ne!(replay["id"], first["id"]);
    assert_eq!(replay["body"], first["body"]);
    restarted.server_time += 600;
    let poll = wire.changed(&restarted, cursor.clone());
    let handles: Vec<_> = poll["body"]["changes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["handle"].as_str().unwrap())
        .collect();
    assert_eq!(
        handles,
        [
            "I_synthetic-2",
            "I_synthetic-3",
            "I_synthetic-4",
            "I_synthetic-6"
        ]
    );
    assert_eq!(
        wire.changed(&restarted, json!("bad%"))["code"],
        "cursorExpired"
    );
    restarted.repo.id += 1;
    assert_eq!(wire.changed(&restarted, cursor)["code"], "cursorExpired");
}

#[test]
fn spec_provider_009_github_shift() {
    let wire = Wire::new();
    let mut github = repository(history());
    let cursor = pending(&github.repo, github.server_time);
    github.entries.remove(0);
    let replay = wire.changed(&github, cursor);
    assert_eq!(replay["body"]["more"], false);
    assert_eq!(replay["body"]["changes"][3]["handle"], "I_synthetic-6");
    let mut pulls = history();
    for entry in &mut pulls[..5] {
        entry["pull_request"] = json!({});
    }
    let github = repository(pulls);
    let last = wire.changed(&github, Value::Null);
    assert_eq!(last["body"]["more"], false);
    assert_eq!(last["body"]["changes"][0]["handle"], "I_synthetic-6");
}

fn pending(repo: &RepoIdentity, began: i64) -> Value {
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
    let old = json!({"repository":repo.id,"name":repo.name.to_string(),"pending":[began,5,5],"since":null});
    json!(URL_SAFE_NO_PAD.encode(old.to_string()))
}

#[test]
fn invalid_github_input_cannot_advance_the_checkpoint() {
    let wire = Wire::new();
    for (field, value) in [
        ("node_id", Value::Null),
        ("project_status", json!({"private":"synthetic"})),
        ("labels", json!([{"color":"123456"}])),
        ("state", json!("merged")),
        ("updated_at", json!("not a date")),
    ] {
        let mut second = issue(2);
        second[field] = value;
        let github = repository(vec![issue(1), second]);
        let reply = wire.changed(&github, Value::Null);
        assert_eq!(reply["code"], "unavailable");
        assert!(reply.get("body").is_none());
    }
}

#[test]
fn spec_provider_017_github_transfer() {
    let wire = Wire::new();
    let original = repository(vec![issue(7)]);
    let page = wire.changed(&original, Value::Null);
    let mut other = repository(vec![issue(7)]);
    other.repo.id += 1;
    assert_eq!(
        wire.call(&other, "open", json!({"scope":scope(&original.repo)}))["code"],
        "revoked"
    );
    assert_eq!(
        wire.changed(&other, page["body"]["cursor"].clone())["code"],
        "cursorExpired"
    );
    let fresh = wire.changed(&other, Value::Null);
    let left = &page["body"]["changes"][0];
    let right = &fresh["body"]["changes"][0];
    assert_eq!(left["handle"], right["handle"]);
    assert_eq!(left["address"]["item"], right["address"]["item"]);
    assert_ne!(left["address"]["scope"], right["address"]["scope"]);
}

#[test]
fn synthetic_github_handoff_pages_match_storage_witness() {
    let wire = Wire {
        classification: "shareable",
        ..Wire::new()
    };
    let mut github = repository(vec![issue(7)]);
    let mut cursor = Value::Null;
    let mut pages = Vec::new();
    for closed in [false, true] {
        if closed {
            github.server_time += 60;
            github.entries[0]["updated_at"] = json!("2026-11-29T22:17:29Z");
            github.entries[0]["state"] = json!("closed");
            github.entries[0]["state_reason"] = json!("completed");
        }
        let page = wire.changed(&github, cursor.clone());
        let descriptor = &page["body"]["changes"][0];
        let content = wire.read(&github, descriptor);
        cursor = page["body"]["cursor"].clone();
        pages.push(
            json!({"classification":page["classification"],"page":page["body"],"issue":content}),
        );
    }
    let expected: Value = serde_json::from_str(include_str!(
        "../../../../protocol/providers/github-handoff.json"
    ))
    .unwrap();
    assert_eq!(json!(pages), expected);
}

#[test]
fn same_date_replays_deterministically_without_repeating_the_current_cursor() {
    let wire = Wire::new();
    let mut github = repository(vec![issue(7)]);
    let mut cursor = Value::Null;
    for title in ["start", "edited", "edited", "edited"] {
        github.entries[0]["title"] = json!(title);
        let next = wire.changed(&github, cursor.clone());
        assert_eq!(next["body"], wire.changed(&github, cursor.clone())["body"]);
        assert_ne!(next["body"]["cursor"], cursor);
        assert_eq!(
            wire.read(&github, &next["body"]["changes"][0])["title"],
            title
        );
        cursor = next["body"]["cursor"].clone();
    }
}
