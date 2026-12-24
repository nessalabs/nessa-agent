use std::sync::{Arc, Mutex};

use nessa_auth::application::ports::Clock;
use nessa_contract_machines::methods::{AwayKeysDelete, AwayKeysLend, AwayKeysList, AwayKeysSet};
use nessa_gateway_frame::testing::{ask, owner, person, Happened, Said};
use nessa_types::agents::AgentId;
use nessa_vault::application::{SecretStore, SecretUnavailable};
use serde_json::{json, Value};
use zeroize::Zeroizing;

use super::application::{
    AgentsHere, AwayKeyPolicyEvaluator, AwayKeys, Before, Borrowing, KeyAction, KeyAudit, KeyCause,
    KeyDecision, KeyEntry, KeyError, KeyEvent, KeyPolicyUnavailable, KeyUse,
};
use super::infrastructure::{CedarKeyPolicy, DurableKeyAudit, LentAgentCredentials};
use super::AwayKeysArea;
use crate::agents::application::{AgentCredentialKind, AgentCredentialSource, NoCredential};

const KEY: &str = "sk-made-up-0123456789-abcdef-0123";
const NEXT: &str = "sk-made-up-fedcba9876543210-32100";

struct Noon;

impl Clock for Noon {
    fn unix_milliseconds(&self) -> u64 {
        43_200_000
    }
}

#[derive(Default)]
struct Entry {
    kept: Mutex<Option<Vec<u8>>>,
    problem: Mutex<Option<SecretUnavailable>>,
    refuses_changes: Mutex<bool>,
}

impl Entry {
    fn answers(&self) -> Result<(), SecretUnavailable> {
        self.problem.lock().unwrap().map_or(Ok(()), Err)
    }

    fn changes(&self) -> Result<(), SecretUnavailable> {
        self.answers()?;
        if *self.refuses_changes.lock().unwrap() {
            return Err(SecretUnavailable::Unavailable);
        }
        Ok(())
    }

    fn holds(&self, text: &str) -> bool {
        let kept = self.kept.lock().unwrap();
        kept.as_ref()
            .is_some_and(|bytes| String::from_utf8_lossy(bytes).contains(text))
    }
}

impl SecretStore for Entry {
    fn read(&self) -> Result<Option<Zeroizing<Vec<u8>>>, SecretUnavailable> {
        self.answers()?;
        Ok(self.kept.lock().unwrap().clone().map(Zeroizing::new))
    }

    fn write(&self, bytes: &[u8]) -> Result<(), SecretUnavailable> {
        self.changes()?;
        *self.kept.lock().unwrap() = Some(bytes.to_vec());
        Ok(())
    }

    fn delete(&self) -> Result<(), SecretUnavailable> {
        self.changes()?;
        *self.kept.lock().unwrap() = None;
        Ok(())
    }
}

#[derive(Default)]
struct Record {
    events: Mutex<Vec<KeyEvent>>,
    room: Mutex<Option<usize>>,
}

impl Record {
    fn keeps_only(&self, more: usize) {
        *self.room.lock().unwrap() = Some(more);
    }

    fn actions(&self) -> Vec<KeyAction> {
        let events = std::mem::take(&mut *self.events.lock().unwrap());
        events.into_iter().map(|event| event.action).collect()
    }
}

#[async_trait::async_trait]
impl KeyAudit for Record {
    async fn record(&self, event: KeyEvent) -> Result<(), String> {
        if let Some(room) = self.room.lock().unwrap().as_mut() {
            if *room == 0 {
                return Err("full".to_owned());
            }
            *room -= 1;
        }
        self.events.lock().unwrap().push(event);
        Ok(())
    }
}

#[derive(Default)]
struct Looks(Mutex<usize>);

impl AgentsHere for Looks {
    fn look_whether_they_are_signed_in(&self) {
        *self.0.lock().unwrap() += 1;
    }
}

struct Desk {
    area: AwayKeysArea,
    entry: Arc<Entry>,
    record: Arc<Record>,
    lent: Arc<LentAgentCredentials>,
    looks: Arc<Looks>,
}

struct NoAnswer;

impl AwayKeyPolicyEvaluator for NoAnswer {
    fn may_use(&self, _: &str, _: &KeyUse) -> Result<KeyDecision, KeyPolicyUnavailable> {
        Err(KeyPolicyUnavailable)
    }
}

fn desk_on(audit: Arc<dyn KeyAudit>, record: Arc<Record>) -> Desk {
    desk_under(Arc::new(CedarKeyPolicy::new().unwrap()), audit, record)
}

fn desk_under(
    policy: Arc<dyn AwayKeyPolicyEvaluator>,
    audit: Arc<dyn KeyAudit>,
    record: Arc<Record>,
) -> Desk {
    let entry = Arc::new(Entry::default());
    let lent = Arc::new(LentAgentCredentials::new(Arc::new(NoCredential)));
    let looks = Arc::new(Looks::default());
    let entries = [AgentId::CLAUDE, AgentId::CODEX].map(|agent| KeyEntry {
        agent,
        entry: entry.clone(),
    });
    Desk {
        area: AwayKeysArea {
            keys: Arc::new(AwayKeys::new(entries.into(), policy, audit.clone())),
            borrowing: Some(Arc::new(Borrowing::new(lent.clone(), looks.clone(), audit))),
        },
        entry,
        record,
        lent,
        looks,
    }
}

fn desk() -> Desk {
    let record = Arc::new(Record::default());
    desk_on(record.clone(), record)
}

type Answer = Result<Value, Said>;

impl Desk {
    async fn list(&self) -> Answer {
        ask::<AwayKeysList>(&self.area, &owner(person("ada", "o1")), json!({})).await
    }

    async fn save(&self, agent: &str, key: &str) -> Answer {
        let params = json!({ "requestId": "r1", "agent": agent, "key": key });
        ask::<AwayKeysSet>(&self.area, &owner(person("ada", "o1")), params).await
    }

    async fn forget(&self, agent: &str) -> Answer {
        let params = json!({ "requestId": "r1", "agent": agent });
        ask::<AwayKeysDelete>(&self.area, &owner(person("ada", "o1")), params).await
    }

    async fn lend(&self, agent: &str, key: &str) -> Answer {
        let params = json!({ "requestId": "r1", "agent": agent, "key": key });
        ask::<AwayKeysLend>(
            self.area.borrowing.as_deref().unwrap(),
            &owner(person("ada", "o1")),
            params,
        )
        .await
    }

    fn runs_on(&self) -> Option<String> {
        let credential = self.lent.read(AgentId::CLAUDE).unwrap()?;
        assert_eq!(credential.kind(), AgentCredentialKind::ApiKey);
        Some(credential.expose().to_owned())
    }
}

fn wanted(who: &str) -> KeyUse {
    KeyUse {
        thread: "t1".to_owned(),
        machine: Some("m1".to_owned()),
        cause: KeyCause::MessageStarted,
        made_for_it: true,
        agent: "claude".to_owned(),
        who: who.to_owned(),
    }
}

fn told(saved: bool) -> Value {
    json!({ "keys": [{ "agent": "claude", "saved": saved }], "complete": true })
}

fn nothing(code: &'static str) -> Answer {
    Err((Happened::Nothing, code, None))
}

fn unknown(code: &'static str) -> Answer {
    Err((Happened::Unknown, code, None))
}

#[tokio::test]
async fn spec_threadkey_004_the_key_is_only_in_the_vault() {
    let folder = tempfile::tempdir().unwrap();
    let audit = DurableKeyAudit::new(folder.path().join("audit"), Arc::new(Noon));
    let desk = desk_on(Arc::new(audit), Arc::default());
    let mut said = vec![
        desk.list().await.unwrap(),
        desk.save("claude", KEY).await.unwrap(),
        desk.list().await.unwrap(),
        desk.lend("claude", KEY).await.unwrap(),
    ];
    let key = desk.area.keys.take(&wanted("ada")).await.unwrap();
    assert_eq!(key.key.expose(), KEY);
    desk.area.keys.lent(&wanted("ada"), Ok(())).await.unwrap();
    assert!(!format!("{key:?}").contains(KEY));
    assert!(desk.entry.holds(KEY));
    said.push(desk.forget("claude").await.unwrap());
    assert!(!desk.entry.holds(KEY));
    assert!(said.iter().all(|said| !said.to_string().contains(KEY)));
    let mut kept = 0;
    for file in std::fs::read_dir(folder.path().join("audit")).unwrap() {
        let text = std::fs::read_to_string(file.unwrap().path()).unwrap();
        assert!(!text.contains(KEY), "{text}");
        let record: Value = serde_json::from_str(&text).unwrap();
        let initiator = match record["action"].as_str().unwrap() {
            "lent" | "lend_asked" => {
                json!({"kind": "thread", "sessionId": "t1", "threadOf": "ada"})
            }
            _ => json!({"kind": "principal", "principalId": "ada"}),
        };
        assert_eq!(record["initiator"], initiator);
        assert_eq!(record["agent"], "claude");
        kept += 1;
    }
    assert_eq!(kept, 7);
}

#[tokio::test]
async fn spec_threadkey_001_an_agent_that_takes_no_key_is_refused() {
    let desk = desk();
    assert_eq!(desk.list().await.unwrap(), told(false));
    for agent in ["codex", "nobody", "Not a name"] {
        let refused = nothing("away_key_not_taken");
        assert_eq!(desk.save(agent, KEY).await, refused);
        assert_eq!(desk.forget(agent).await, refused);
        assert_eq!(desk.lend(agent, KEY).await, refused);
        let mut wanted = wanted("ada");
        wanted.agent = agent.to_owned();
        assert_eq!(desk.area.keys.take(&wanted).await, Err(KeyError::NotTaken));
    }
    assert!(!desk.entry.holds(KEY));
    let saved = desk.area.keys.is_there(&wanted("ada")).await;
    assert_eq!(saved, Err(KeyError::NotSaved));
}

#[tokio::test]
async fn spec_threadkey_006_odd_keys_are_refused() {
    let desk = desk();
    let long = "k".repeat(513);
    for key in ["", "short", "has a space in the middle", long.as_str()] {
        assert_eq!(desk.save("claude", key).await, nothing("invalid_request"));
        assert_eq!(desk.lend("claude", key).await, nothing("invalid_request"));
    }
    assert!(desk.record.actions().is_empty());
}

#[tokio::test]
async fn spec_threadkey_003_another_persons_thread_is_lent_nothing() {
    let desk = desk();
    desk.save("claude", KEY).await.unwrap();
    desk.record.actions();
    let keys = &desk.area.keys;
    assert_eq!(keys.take(&wanted("bob")).await, Err(KeyError::NotAllowed));
    assert_eq!(
        keys.is_there(&wanted("bob")).await,
        Err(KeyError::NotAllowed)
    );
    let events = desk.record.events.lock().unwrap().clone();
    assert!(events.iter().all(|event| event.policies == Some(vec![])));
    let mut theirs = wanted("ada");
    theirs.made_for_it = false;
    assert_eq!(keys.take(&theirs).await, Err(KeyError::NotAllowed));
    assert_eq!(
        desk.record.actions(),
        [KeyAction::NotLent("not_allowed"); 3]
    );
    assert_eq!(keys.take(&wanted("ada")).await.unwrap().key.expose(), KEY);
}

#[tokio::test]
async fn spec_threadkey_002_a_lent_key_is_kept_in_memory_only() {
    let desk = desk();
    assert_eq!(desk.runs_on(), None);
    desk.lend("claude", KEY).await.unwrap();
    assert_eq!(desk.runs_on().as_deref(), Some(KEY));
    assert!(desk.entry.kept.lock().unwrap().is_none());
    desk.lend("claude", KEY).await.unwrap();
    desk.lend("claude", NEXT).await.unwrap();
    assert_eq!(desk.runs_on().as_deref(), Some(NEXT));
    assert_eq!(*desk.looks.0.lock().unwrap(), 3);
    assert_eq!(desk.record.actions(), [KeyAction::Borrowed; 3]);
}

#[tokio::test]
async fn spec_threadkey_005_every_change_and_use_is_on_record() {
    let desk = desk();
    desk.save("claude", KEY).await.unwrap();
    let first = desk.area.keys.take(&wanted("ada")).await.unwrap();
    let again = desk.area.keys.take(&wanted("ada")).await.unwrap();
    assert_eq!(first, again);
    desk.area
        .keys
        .lent(&wanted("ada"), Err("refused"))
        .await
        .unwrap();
    let events = desk.record.events.lock().unwrap().clone();
    let lent = events.last().unwrap();
    assert_eq!(lent.thread.as_deref(), Some("t1"));
    assert_eq!(lent.machine.as_deref(), Some("m1"));
    assert_eq!(lent.by, "ada");
    let named = Some(vec!["away-key.own-thread-on-its-own-machine".to_owned()]);
    assert_eq!(events[2].policies, named);
    assert_eq!(events[0].before, Some(Before::Nothing));
    assert_eq!(events[0].request.as_deref(), Some("r1"));
    assert_eq!(
        desk.record.actions(),
        [
            KeyAction::SaveAsked,
            KeyAction::Saved,
            KeyAction::LendAsked,
            KeyAction::LendAsked,
            KeyAction::LendFailed("refused"),
        ]
    );
    desk.save("claude", KEY).await.unwrap();
    let anew = desk.area.keys.take(&wanted("ada")).await.unwrap();
    assert_ne!(first.id, anew.id);
    desk.record.actions();
    *desk.entry.refuses_changes.lock().unwrap() = true;
    let failed = unknown("away_key_storage_unavailable");
    assert_eq!(desk.save("claude", NEXT).await, failed);
    assert_eq!(desk.forget("claude").await, failed);
    let events = desk.record.events.lock().unwrap().clone();
    let hers = Some(Before::SavedBy("ada".into()));
    assert!(events.iter().all(|event| event.before == hers));
    assert_eq!(
        desk.record.actions(),
        [
            KeyAction::SaveAsked,
            KeyAction::SaveFailed("storage_unavailable"),
            KeyAction::ForgetAsked,
            KeyAction::ForgetFailed("storage_unavailable"),
        ]
    );
}

#[tokio::test]
async fn spec_threadkey_005_a_policy_without_an_answer_lends_nothing_and_is_on_record() {
    let record = Arc::new(Record::default());
    let desk = desk_under(Arc::new(NoAnswer), record.clone(), record);
    desk.save("claude", KEY).await.unwrap();
    desk.record.actions();
    let unanswered = Some(KeyError::PolicyUnavailable);
    assert_eq!(desk.area.keys.take(&wanted("ada")).await.err(), unanswered);
    assert_eq!(
        desk.area.keys.is_there(&wanted("ada")).await.err(),
        unanswered
    );
    let events = desk.record.events.lock().unwrap().clone();
    assert!(events.iter().all(|event| event.policies.is_none()));
    let refused = KeyAction::NotLent("policy_unavailable");
    assert_eq!(desk.record.actions(), [refused, refused]);
}

#[tokio::test]
async fn spec_threadkey_005_nothing_happens_without_a_record() {
    let desk = desk();
    desk.save("claude", KEY).await.unwrap();
    desk.record.keeps_only(0);
    let unrecorded = "away_key_audit_unavailable";
    assert_eq!(desk.save("claude", NEXT).await, nothing(unrecorded));
    assert_eq!(desk.forget("claude").await, nothing(unrecorded));
    assert_eq!(desk.lend("claude", KEY).await, nothing(unrecorded));
    assert_eq!(
        desk.area.keys.take(&wanted("ada")).await,
        Err(KeyError::Unrecorded { done: false })
    );
    assert!(desk.entry.holds(KEY));
    assert_eq!(desk.runs_on(), None);
    desk.record.keeps_only(1);
    assert_eq!(desk.save("claude", NEXT).await, unknown(unrecorded));
    assert!(desk.entry.holds(NEXT));
}

#[tokio::test]
async fn spec_threadkey_006_a_locked_vault_is_said() {
    let desk = desk();
    desk.save("claude", KEY).await.unwrap();
    *desk.entry.problem.lock().unwrap() = Some(SecretUnavailable::Locked);
    let locked = nothing("vault_locked");
    assert_eq!(desk.list().await, locked);
    assert_eq!(desk.save("claude", NEXT).await, locked);
    assert_eq!(desk.forget("claude").await, locked);
    assert_eq!(
        desk.area.keys.take(&wanted("ada")).await,
        Err(KeyError::VaultLocked)
    );
    *desk.entry.problem.lock().unwrap() = None;
    *desk.entry.kept.lock().unwrap() = Some(b"{}".to_vec());
    assert_eq!(
        desk.area.keys.take(&wanted("ada")).await,
        Err(KeyError::Unreadable)
    );
    assert_eq!(desk.save("claude", NEXT).await.unwrap(), told(true));
    let taken = desk.area.keys.take(&wanted("ada")).await.unwrap();
    assert_eq!(taken.key.expose(), NEXT);
}

#[tokio::test]
async fn spec_threadkey_003_only_a_machine_of_a_thread_can_be_lent_a_key() {
    let AwayKeysArea { keys, borrowing } = desk().area;
    let here = AwayKeysArea {
        keys: keys.clone(),
        borrowing: None,
    };
    assert!(here.routes().waits("awayKeys.lend"));
    let there = AwayKeysArea { keys, borrowing };
    assert!(!there.routes().waits("awayKeys.lend"));
}

#[test]
fn spec_threadkey_006_the_protocol_takes_the_same_keys() {
    let protocol: Value =
        serde_json::from_str(include_str!("../../../../protocol/product/v1.json")).unwrap();
    for (params, field, shortest, longest) in [
        ("AwayKeySetParams", "key", 32, 512),
        ("AwayKeyLendParams", "key", 32, 512),
        ("AwayKeySetParams", "requestId", 1, 256),
    ] {
        let field = &protocol["$defs"][params]["properties"][field];
        assert_eq!(field["minLength"], shortest, "{params}");
        assert_eq!(field["maxLength"], longest, "{params}");
    }
}
