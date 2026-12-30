use std::future::Future;
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc, Mutex,
};

use nessa_auth_ports::application::ports::Clock;
use nessa_contract_machines::methods::{SecretsDelete, SecretsLend, SecretsList, SecretsSet};
use nessa_gateway_frame::testing::{ask, owner, person, Happened, Said};
use nessa_vault::application::{SecretStore, SecretUnavailable};
use serde_json::{json, Value};
use tokio::sync::Semaphore;
use zeroize::Zeroizing;

use super::application::{
    KeptIn, NamedSecrets, Progress, SecretAct, SecretAudit, SecretCause, SecretError, SecretEvent,
    SecretPolicyUnavailable, SecretUsePolicyEvaluator, Turn, UseDecision, WantedUse, HELD_FOR_MS,
};
use super::domain::{SecretName, SecretValue, MOST_CHATS, MOST_KEPT};
use super::infrastructure::{CedarSecretPolicy, DurableSecretAudit, StoredRing};
use super::NamedSecretsArea;

mod chat_secrets;

const KEY: &str = "sk-made-up-0123456789-abcdef-0123";
const NEXT: &str = "sk-made-up-fedcba9876543210-32100";
const NAME: &str = "OPENAI_API_KEY";
const CHAT: &str = "11111111-1111-4111-8111-111111111111";
const OTHER: &str = "22222222-2222-4222-8222-222222222222";

#[derive(Default)]
struct Time(AtomicU64);

impl Clock for Time {
    fn unix_milliseconds(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

#[derive(Default)]
struct Entry {
    kept: Mutex<Option<Vec<u8>>>,
    problem: Mutex<Option<SecretUnavailable>>,
    refuses_changes: Mutex<bool>,
    never_set_up: Mutex<bool>,
}

impl Entry {
    fn holds(&self, text: &str) -> bool {
        let kept = self.kept.lock().unwrap();
        kept.as_ref()
            .is_some_and(|bytes| String::from_utf8_lossy(bytes).contains(text))
    }

    fn turn(&self, problem: Option<SecretUnavailable>) {
        *self.problem.lock().unwrap() = problem;
    }
}

impl SecretStore for Entry {
    fn read(&self) -> Result<Option<Zeroizing<Vec<u8>>>, SecretUnavailable> {
        self.problem.lock().unwrap().map_or(Ok(()), Err)?;
        Ok(self.kept.lock().unwrap().clone().map(Zeroizing::new))
    }

    fn write(&self, bytes: &[u8]) -> Result<(), SecretUnavailable> {
        if *self.refuses_changes.lock().unwrap() {
            return Err(SecretUnavailable::Unavailable);
        }
        *self.kept.lock().unwrap() = Some(bytes.to_vec());
        Ok(())
    }

    fn delete(&self) -> Result<(), SecretUnavailable> {
        unreachable!("named keys share one entry, which is only ever rewritten")
    }

    fn was_ever_set_up(&self) -> bool {
        !*self.never_set_up.lock().unwrap()
    }
}

#[derive(Default)]
struct Record {
    events: Mutex<Vec<SecretEvent>>,
    room: Mutex<Option<usize>>,
    gate: Mutex<Option<Arc<Semaphore>>>,
}

impl Record {
    fn keeps_only(&self, more: usize) {
        *self.room.lock().unwrap() = Some(more);
    }

    fn ends(&self) -> usize {
        let events = self.events.lock().unwrap();
        let ends = events.iter().filter(|event| event.act == SecretAct::End);
        ends.count()
    }

    fn took(&self) -> Vec<(SecretAct, Progress)> {
        let events = std::mem::take(&mut *self.events.lock().unwrap());
        let events = events.into_iter();
        events.map(|event| (event.act, event.progress)).collect()
    }
}

#[async_trait::async_trait]
impl SecretAudit for Record {
    async fn record(&self, event: SecretEvent) -> Result<(), String> {
        if let Some(room) = self.room.lock().unwrap().as_mut() {
            if *room == 0 {
                return Err("full".to_owned());
            }
            *room -= 1;
        }
        let asked = event.progress == Progress::Asked;
        self.events.lock().unwrap().push(event);
        let gate = self.gate.lock().unwrap().take_if(|_| asked);
        if let Some(gate) = gate {
            gate.acquire().await.unwrap().forget();
        }
        Ok(())
    }
}

struct NoAnswer;

impl SecretUsePolicyEvaluator for NoAnswer {
    fn may_use(&self, _: &WantedUse) -> Result<UseDecision, SecretPolicyUnavailable> {
        Err(SecretPolicyUnavailable)
    }
}

type Answer = Result<Value, Said>;

struct Desk {
    area: NamedSecretsArea,
    entry: Arc<Entry>,
    record: Arc<Record>,
    time: Arc<Time>,
}

fn desk_with(
    policy: Arc<dyn SecretUsePolicyEvaluator>,
    audit: Option<Arc<dyn SecretAudit>>,
) -> Desk {
    let entry = Arc::new(Entry::default());
    let record = Arc::new(Record::default());
    let time = Arc::new(Time::default());
    let audit = audit.unwrap_or_else(|| record.clone());
    let secrets = NamedSecrets::new(
        Arc::new(StoredRing::new(entry.clone())),
        policy,
        audit,
        time.clone(),
    );
    Desk {
        area: NamedSecretsArea {
            secrets: Arc::new(secrets),
        },
        entry,
        record,
        time,
    }
}

fn desk() -> Desk {
    desk_with(Arc::new(CedarSecretPolicy::new().unwrap()), None)
}

fn new_key(name: &str, value: &str, chat: &str, kept_in: &str) -> Value {
    json!({
        "requestId": "r1", "name": name, "value": value, "sessionId": chat,
        "keptIn": kept_in, "service": "OpenAI",
    })
}

impl Desk {
    async fn set_as(&self, who: &'static str, params: Value) -> Answer {
        ask::<SecretsSet>(&self.area, &owner(person(who, "o1")), params).await
    }

    async fn set(&self, value: &str, chat: &str, kept_in: &str) -> Answer {
        self.set_as("ada", new_key(NAME, value, chat, kept_in))
            .await
    }

    async fn list(&self, who: &'static str) -> Answer {
        ask::<SecretsList>(&self.area, &owner(person(who, "o1")), json!({})).await
    }

    async fn give(&self, who: &'static str, chat: &str) -> Answer {
        let params = json!({ "requestId": "r2", "name": NAME, "sessionId": chat });
        ask::<SecretsLend>(&self.area, &owner(person(who, "o1")), params).await
    }

    async fn delete(&self, who: &'static str) -> Answer {
        let params = json!({ "requestId": "r3", "name": NAME });
        ask::<SecretsDelete>(&self.area, &owner(person(who, "o1")), params).await
    }

    async fn takes(&self, who: &str, chat: &str) -> Result<String, SecretError> {
        let taken = self.area.secrets.take(&name(NAME), turn(who, chat)).await;
        taken.map(|value| value.expose().to_owned())
    }
}

fn name(name: &str) -> SecretName {
    SecretName::new(name).unwrap()
}

fn turn<'a>(who: &'a str, chat: &'a str) -> Turn<'a> {
    Turn {
        request: "call-1",
        who,
        chat,
    }
}

fn told(kept_in: &str, ends: Option<u64>) -> Value {
    let mut item = json!({
        "name": NAME, "service": "OpenAI", "lastFour": "0123", "keptIn": kept_in,
    });
    if let Some(ends) = ends {
        item["endsAtMs"] = json!(ends);
    }
    json!({ "items": [item], "vaultLocked": false })
}

fn told_to_chat(kept_in: &str, ends: Option<u64>) -> Value {
    let mut told = told(kept_in, ends);
    told["items"][0]["inSession"] = json!(true);
    told
}

fn nothing_listed() -> Value {
    json!({ "items": [], "vaultLocked": false })
}

fn nothing(code: &'static str) -> Answer {
    Err((Happened::Nothing, code, None))
}

fn unknown(code: &'static str) -> Answer {
    Err((Happened::Unknown, code, None))
}

#[tokio::test]
async fn spec_namedsecret_006_held_for_a_day() {
    let desk = desk();
    let held = told_to_chat("memory", Some(HELD_FOR_MS));
    assert_eq!(desk.set(KEY, CHAT, "memory").await.unwrap(), held);
    assert!(desk.entry.kept.lock().unwrap().is_none());
    desk.time.0.store(HELD_FOR_MS - 1, Ordering::SeqCst);
    assert_eq!(desk.takes("ada", CHAT).await.unwrap(), KEY);
    desk.time.0.store(HELD_FOR_MS, Ordering::SeqCst);
    assert_eq!(desk.takes("ada", CHAT).await, Err(SecretError::NotFound));
    assert_eq!(desk.list("ada").await.unwrap(), nothing_listed());
}

#[tokio::test]
async fn spec_namedsecret_010_a_key_whose_day_is_over_is_on_record_once() {
    let desk = desk();
    desk.set(KEY, CHAT, "memory").await.unwrap();
    desk.time.0.store(HELD_FOR_MS, Ordering::SeqCst);
    desk.record.took();
    desk.record.keeps_only(0);
    assert_eq!(desk.list("ada").await.unwrap(), nothing_listed());
    *desk.record.room.lock().unwrap() = None;
    assert_eq!(desk.list("ada").await.unwrap(), nothing_listed());
    assert_eq!(desk.list("ada").await.unwrap(), nothing_listed());
    let events = std::mem::take(&mut *desk.record.events.lock().unwrap());
    let [ended] = &events[..] else {
        panic!("one end, on record once: {events:?}")
    };
    assert_eq!(
        (ended.act, ended.progress),
        (SecretAct::End, Progress::Done)
    );
    assert_eq!(ended.cause, SecretCause::TimeWasUp);
    assert_eq!((ended.name.as_str(), ended.by.as_str()), (NAME, "ada"));
    assert_eq!(ended.before, Some(vec![KeptIn::Memory]));
    desk.set(NEXT, CHAT, "memory").await.unwrap();
    assert_eq!(desk.takes("ada", CHAT).await.unwrap(), NEXT);
}

async fn day_ends_during<T>(desk: &Desk, listed: bool, change: impl Future<Output = T>) -> T {
    let gate = Arc::new(Semaphore::new(0));
    *desk.record.gate.lock().unwrap() = Some(gate.clone());
    let day_ends = async {
        while desk.record.gate.lock().unwrap().is_some() {
            tokio::task::yield_now().await;
        }
        desk.time.0.store(HELD_FOR_MS, Ordering::SeqCst);
        if listed {
            desk.list("ada").await.unwrap();
        }
        gate.add_permits(1);
    };
    tokio::join!(change, day_ends).0
}

#[tokio::test]
async fn spec_namedsecret_010_a_day_over_during_a_change_is_on_record_once() {
    for listed in [false, true] {
        let desk = desk();
        desk.set(KEY, CHAT, "memory").await.unwrap();
        let given = day_ends_during(&desk, listed, desk.give("ada", OTHER));
        given.await.unwrap();
        for _ in 0..2 {
            assert_eq!(desk.list("ada").await.unwrap(), nothing_listed());
        }
        assert_eq!(desk.record.ends(), 1, "the changed key, listed: {listed}");
    }
    for listed in [false, true] {
        let desk = desk();
        desk.set(KEY, CHAT, "memory").await.unwrap();
        let other = desk.set_as("ada", new_key("OTHER", NEXT, CHAT, "vault"));
        day_ends_during(&desk, listed, other).await.unwrap();
        for _ in 0..2 {
            let items = &desk.list("ada").await.unwrap()["items"];
            assert_eq!(items.as_array().unwrap().len(), 1);
            assert_eq!(items[0]["name"], "OTHER");
        }
        assert_eq!(desk.record.ends(), 1, "another key, listed: {listed}");
    }
}

#[tokio::test]
async fn spec_namedsecret_010_a_key_deleted_or_kept_again_as_its_day_ends() {
    for listed in [false, true] {
        let desk = desk();
        desk.set(KEY, CHAT, "memory").await.unwrap();
        day_ends_during(&desk, listed, desk.delete("ada"))
            .await
            .unwrap();
        assert_eq!(desk.list("ada").await.unwrap(), nothing_listed());
        assert_eq!(desk.record.ends(), usize::from(listed));
    }
    for listed in [false, true] {
        let desk = desk();
        desk.set(KEY, CHAT, "memory").await.unwrap();
        desk.time.0.store(1, Ordering::SeqCst);
        let again = desk.set(KEY, CHAT, "memory");
        day_ends_during(&desk, listed, again).await.unwrap();
        assert_eq!(desk.takes("ada", CHAT).await.unwrap(), KEY);
        assert_eq!(desk.record.ends(), usize::from(listed));
    }
}

#[tokio::test]
async fn spec_namedsecret_006_saved_in_the_vault() {
    let desk = desk();
    desk.set(KEY, OTHER, "memory").await.unwrap();
    assert_eq!(
        desk.set(KEY, CHAT, "vault").await.unwrap(),
        told_to_chat("vault", None)
    );
    assert!(desk.entry.holds(KEY));
    desk.time.0.store(10 * HELD_FOR_MS, Ordering::SeqCst);
    for chat in [CHAT, OTHER] {
        assert_eq!(desk.takes("ada", chat).await.unwrap(), KEY);
    }
    assert_eq!(
        desk.set(KEY, CHAT, "memory").await.unwrap(),
        told_to_chat("vault", None)
    );
}

#[tokio::test]
async fn spec_namedsecret_006_a_locked_vault_keeps_its_keys_to_itself() {
    let desk = desk();
    desk.set(KEY, CHAT, "vault").await.unwrap();
    desk.entry.turn(Some(SecretUnavailable::Locked));
    let locked = json!({ "items": [], "vaultLocked": true });
    assert_eq!(desk.list("ada").await.unwrap(), locked);
    assert_eq!(desk.set(NEXT, CHAT, "vault").await, nothing("vault_locked"));
    assert_eq!(desk.give("ada", OTHER).await, nothing("vault_locked"));
    assert_eq!(desk.delete("ada").await, nothing("vault_locked"));
    assert_eq!(desk.takes("ada", CHAT).await, Err(SecretError::VaultLocked));
}

#[tokio::test]
async fn spec_namedsecret_006_a_vault_nobody_set_up() {
    let desk = desk();
    desk.entry.turn(Some(SecretUnavailable::Locked));
    *desk.entry.never_set_up.lock().unwrap() = true;
    let none = json!({ "items": [], "vaultLocked": false });
    assert_eq!(desk.list("ada").await.unwrap(), none);
    assert_eq!(desk.takes("ada", CHAT).await, Err(SecretError::NotFound));
    assert_eq!(desk.give("ada", CHAT).await, nothing("secret_not_found"));
    desk.set(KEY, CHAT, "memory").await.unwrap();
    assert_eq!(desk.takes("ada", CHAT).await.unwrap(), KEY);
    assert_eq!(desk.takes("ada", OTHER).await, Err(SecretError::NotAllowed));
}

#[tokio::test]
async fn spec_namedsecret_007_the_one_shown_is_the_one_used() {
    let desk = desk();
    desk.set(KEY, CHAT, "vault").await.unwrap();
    desk.entry.turn(Some(SecretUnavailable::Locked));
    desk.set(NEXT, CHAT, "memory").await.unwrap();
    let elsewhere = desk.takes("ada", OTHER).await;
    assert_eq!(elsewhere, Err(SecretError::VaultLocked));
    desk.entry.turn(None);
    desk.set(NEXT, CHAT, "memory").await.unwrap();
    let shown = |listed: Value| {
        let items = listed["items"].as_array().unwrap().clone();
        assert_eq!(items.len(), 1);
        items[0]["lastFour"].as_str().unwrap().to_owned()
    };
    assert!(NEXT.ends_with(&shown(desk.list("ada").await.unwrap())));
    desk.give("ada", OTHER).await.unwrap();
    assert_eq!(desk.takes("ada", OTHER).await.unwrap(), NEXT);
    desk.delete("ada").await.unwrap();
    assert!(KEY.ends_with(&shown(desk.list("ada").await.unwrap())));
    assert_eq!(desk.takes("ada", CHAT).await.unwrap(), KEY);
    assert_eq!(desk.takes("ada", OTHER).await, Err(SecretError::NotAllowed));
}

#[tokio::test]
async fn spec_namedsecret_006_no_answer_holds_a_key() {
    let folder = tempfile::tempdir().unwrap();
    let audit = DurableSecretAudit::new(folder.path().join("audit"), Arc::<Time>::default());
    let policy = Arc::new(CedarSecretPolicy::new().unwrap());
    let desk = desk_with(policy, Some(Arc::new(audit)));
    let mut said = vec![
        desk.set(KEY, CHAT, "memory").await.unwrap(),
        desk.set(KEY, CHAT, "vault").await.unwrap(),
        desk.give("ada", OTHER).await.unwrap(),
        desk.list("ada").await.unwrap(),
    ];
    assert_eq!(desk.takes("ada", OTHER).await.unwrap(), KEY);
    let secrets = &desk.area.secrets;
    let key = name(NAME);
    let used = secrets.used(&key, turn("ada", OTHER), Ok(()));
    used.await.unwrap();
    let value = SecretValue::new(Zeroizing::new(KEY.to_owned())).unwrap();
    assert!(!format!("{value:?}").contains(KEY));
    said.push(desk.delete("ada").await.unwrap());
    assert!(!desk.entry.holds(KEY));
    assert!(said.iter().all(|said| !said.to_string().contains(KEY)));
    let mut kept = 0;
    for file in std::fs::read_dir(folder.path().join("audit")).unwrap() {
        let text = std::fs::read_to_string(file.unwrap().path()).unwrap();
        assert!(!text.contains(KEY), "{text}");
        let record: Value = serde_json::from_str(&text).unwrap();
        let initiator = match record["action"].as_str().unwrap() {
            "use" => json!({ "kind": "agent", "sessionId": OTHER, "turnOf": "ada" }),
            _ => json!({ "kind": "principal", "principalId": "ada" }),
        };
        assert_eq!(record["initiator"], initiator);
        assert_eq!(record["name"], NAME);
        kept += 1;
    }
    assert_eq!(kept, 10);
}

#[tokio::test]
async fn spec_namedsecret_007_same_again() {
    for place in ["memory", "vault"] {
        let desk = desk();
        let first = desk.set(KEY, CHAT, place).await.unwrap();
        assert_eq!(desk.set(KEY, CHAT, place).await.unwrap(), first);
        assert_eq!(desk.takes("ada", OTHER).await, Err(SecretError::NotAllowed));
        assert_eq!(desk.set(KEY, OTHER, place).await.unwrap(), first);
        assert_eq!(desk.takes("ada", OTHER).await.unwrap(), KEY);
    }
}

#[tokio::test]
async fn spec_namedsecret_007_name_taken() {
    for first in ["memory", "vault"] {
        for second in ["memory", "vault"] {
            let desk = desk();
            desk.set(KEY, CHAT, first).await.unwrap();
            desk.record.took();
            let refused = nothing("secret_name_taken");
            assert_eq!(desk.set(NEXT, CHAT, second).await, refused);
            let failed = Progress::Failed("name_taken");
            assert_eq!(desk.record.took(), [(SecretAct::Keep, failed)]);
            assert_eq!(desk.takes("ada", CHAT).await.unwrap(), KEY);
        }
    }
}

#[tokio::test]
async fn spec_namedsecret_007_apart_by_person() {
    for place in ["memory", "vault"] {
        let desk = desk();
        desk.set(KEY, CHAT, place).await.unwrap();
        assert_eq!(desk.list("bob").await.unwrap(), nothing_listed());
        assert_eq!(desk.give("bob", CHAT).await, nothing("secret_not_found"));
        assert_eq!(desk.delete("bob").await, nothing("secret_not_found"));
        assert_eq!(desk.takes("bob", CHAT).await, Err(SecretError::NotAllowed));
        let theirs = new_key(NAME, NEXT, CHAT, place);
        desk.set_as("bob", theirs).await.unwrap();
        assert_eq!(desk.takes("bob", CHAT).await.unwrap(), NEXT);
        assert_eq!(desk.takes("ada", CHAT).await.unwrap(), KEY);
    }
}

#[tokio::test]
async fn spec_namedsecret_008_given_to_another_chat() {
    for place in ["memory", "vault"] {
        let desk = desk();
        assert_eq!(desk.give("ada", OTHER).await, nothing("secret_not_found"));
        desk.set(KEY, CHAT, place).await.unwrap();
        let secrets = &desk.area.secrets;
        let (usable, locked) = secrets.usable(turn("ada", OTHER)).await.unwrap();
        assert!(usable.is_empty() && !locked);
        desk.give("ada", OTHER).await.unwrap();
        assert_eq!(desk.takes("ada", OTHER).await.unwrap(), KEY);
        let (usable, _) = secrets.usable(turn("ada", OTHER)).await.unwrap();
        assert_eq!(usable.len(), 1);
        assert!(secrets
            .usable(turn("bob", OTHER))
            .await
            .unwrap()
            .0
            .is_empty());
        for turn in 0..MOST_CHATS {
            let chat = format!("33333333-3333-4333-8333-{turn:012}");
            desk.give("ada", &chat).await.unwrap();
        }
        assert_eq!(desk.takes("ada", OTHER).await, Err(SecretError::NotAllowed));
    }
}

#[tokio::test]
async fn spec_namedsecret_008_saving_a_key_keeps_only_its_last_chats() {
    let desk = desk();
    desk.set(KEY, OTHER, "memory").await.unwrap();
    for turn in 1..MOST_CHATS {
        let chat = format!("33333333-3333-4333-8333-{turn:012}");
        desk.give("ada", &chat).await.unwrap();
    }
    assert_eq!(desk.takes("ada", OTHER).await.unwrap(), KEY);
    desk.set(KEY, CHAT, "vault").await.unwrap();
    assert_eq!(desk.takes("ada", CHAT).await.unwrap(), KEY);
    assert_eq!(desk.takes("ada", OTHER).await, Err(SecretError::NotAllowed));
}

#[tokio::test]
async fn spec_namedsecret_008_no_answer_from_the_policy_is_a_no() {
    let desk = desk_with(Arc::new(NoAnswer), None);
    desk.set(KEY, CHAT, "memory").await.unwrap();
    let refused = Err(SecretError::PolicyUnavailable);
    assert_eq!(desk.takes("ada", CHAT).await, refused);
    assert!(desk.area.secrets.usable(turn("ada", CHAT)).await.is_err());
}

#[tokio::test]
async fn spec_namedsecret_010_every_change_and_use_is_on_record() {
    let desk = desk();
    desk.set(KEY, CHAT, "memory").await.unwrap();
    desk.set(KEY, CHAT, "vault").await.unwrap();
    let events = std::mem::take(&mut *desk.record.events.lock().unwrap());
    let before: Vec<_> = events.iter().map(|event| event.before.clone()).collect();
    let was_held = Some(vec![KeptIn::Memory]);
    assert_eq!(
        before,
        [Some(vec![]), Some(vec![]), was_held.clone(), was_held]
    );
    assert!(events
        .iter()
        .all(|event| event.cause == SecretCause::PersonAsked && event.request == "r1"));
    desk.give("ada", OTHER).await.unwrap();
    desk.takes("ada", OTHER).await.unwrap();
    let key = name(NAME);
    let used = desk
        .area
        .secrets
        .used(&key, turn("ada", OTHER), Err("timed_out"));
    used.await.unwrap();
    desk.takes("bob", OTHER).await.unwrap_err();
    desk.delete("ada").await.unwrap();
    desk.takes("ada", OTHER).await.unwrap_err();
    let (asked, done) = (Progress::Asked, Progress::Done);
    assert_eq!(
        desk.record.took(),
        [
            (SecretAct::Give, asked),
            (SecretAct::Give, done),
            (SecretAct::Use, asked),
            (SecretAct::Use, Progress::Failed("timed_out")),
            (SecretAct::Use, Progress::Failed("not_allowed")),
            (SecretAct::Delete, asked),
            (SecretAct::Delete, done),
            (SecretAct::Use, Progress::Failed("not_found")),
        ]
    );
}

#[tokio::test]
async fn spec_namedsecret_010_nothing_happens_without_a_record() {
    for place in ["memory", "vault"] {
        let desk = desk();
        desk.record.keeps_only(0);
        let refused = nothing("audit_unavailable");
        assert_eq!(desk.set(KEY, CHAT, place).await, refused);
        assert_eq!(desk.list("ada").await.unwrap(), nothing_listed());
        desk.record.keeps_only(1);
        let unsure = unknown("audit_unavailable");
        assert_eq!(desk.set(KEY, CHAT, place).await, unsure);
        desk.record.keeps_only(0);
        assert_eq!(desk.give("ada", OTHER).await, refused);
        assert_eq!(desk.delete("ada").await, refused);
        let unrecorded = Err(SecretError::Unrecorded { done: false });
        assert_eq!(desk.takes("ada", CHAT).await, unrecorded);
        desk.record.keeps_only(1);
        assert_eq!(desk.takes("ada", CHAT).await.unwrap(), KEY);
    }
}

#[tokio::test]
async fn spec_namedsecret_010_a_vault_that_does_not_write_changes_nothing() {
    let desk = desk();
    desk.set(KEY, OTHER, "memory").await.unwrap();
    *desk.entry.refuses_changes.lock().unwrap() = true;
    assert_eq!(desk.set(KEY, CHAT, "vault").await, unknown("unavailable"));
    assert_eq!(
        desk.list("ada").await.unwrap(),
        told("memory", Some(HELD_FOR_MS))
    );
    *desk.entry.kept.lock().unwrap() = Some(b"not a list".to_vec());
    assert_eq!(desk.set(KEY, CHAT, "vault").await, nothing("unavailable"));
    assert!(desk.entry.holds("not a list"));
}

#[tokio::test]
async fn spec_namedsecret_011_listed_and_deleted() {
    for place in ["memory", "vault"] {
        let desk = desk();
        desk.set(KEY, CHAT, place).await.unwrap();
        assert_eq!(desk.delete("ada").await.unwrap(), nothing_listed());
        assert_eq!(desk.takes("ada", CHAT).await, Err(SecretError::NotFound));
        assert_eq!(desk.delete("ada").await, nothing("secret_not_found"));
        assert_eq!(
            desk.set(NEXT, CHAT, place).await.unwrap()["items"][0]["lastFour"],
            "2100"
        );
    }
}

#[tokio::test]
async fn spec_namedsecret_006_odd_keys_names_and_places_are_refused() {
    let desk = desk();
    let long = "k".repeat(2049);
    let good = new_key(NAME, KEY, CHAT, "memory");
    let odd = [
        ("value", "short"),
        ("value", "has a space in the middle"),
        ("value", long.as_str()),
        ("name", ""),
        ("name", "lower_case"),
        ("name", "1_FIRST"),
        ("name", "WITH-DASH"),
        ("sessionId", "not-a-chat"),
        ("keptIn", "elsewhere"),
        ("service", "a\nb"),
        ("requestId", ""),
    ];
    for (field, value) in odd {
        let mut params = good.clone();
        params[field] = json!(value);
        let answer = desk.set_as("ada", params).await;
        assert_eq!(answer, nothing("invalid_request"), "{field}: {value}");
    }
    assert!(desk.record.took().is_empty());
}

#[tokio::test]
async fn spec_namedsecret_006_there_is_an_end_to_how_many_are_kept() {
    for place in ["memory", "vault"] {
        let desk = desk();
        for nth in 0..MOST_KEPT {
            let one = new_key(&format!("KEY_{nth}"), KEY, CHAT, place);
            desk.set_as("ada", one).await.unwrap();
        }
        let refused = nothing("secret_limit_reached");
        assert_eq!(desk.set(KEY, CHAT, place).await, refused);
        let again = new_key("KEY_0", KEY, OTHER, place);
        desk.set_as("ada", again).await.unwrap();
    }
}

#[tokio::test]
async fn spec_namedsecret_007_two_at_once_are_both_kept() {
    let desk = desk();
    let ada = desk.set_as("ada", new_key("ONE", KEY, CHAT, "vault"));
    let next = desk.set_as("ada", new_key("TWO", NEXT, CHAT, "vault"));
    let (ada, next) = tokio::join!(ada, next);
    ada.unwrap();
    next.unwrap();
    let listed = desk.list("ada").await.unwrap();
    assert_eq!(listed["items"].as_array().unwrap().len(), 2);
}
