use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};

use async_trait::async_trait;
use nessa_auth_ports::{application::ports::Clock, domain::CredentialId};
use nessa_device_pairing::alerts::application::{
    AlertChange, AlertKind, AlertsRefused, DeviceToken, Forgotten, PhoneAlerts, PushService,
    WantedAlerts,
};
use nessa_gateway_frame::{
    testing::StandInConnection, ConnectionIds, OnConnection, Opened, UntilItEnds,
};
use nessa_gateway_machines::phone_alerts::{
    Connected, Moment, PhoneAlert, PhoneSees, SendsAlerts, Sent, SomethingChanged, TellsPhones,
    Unreadable, Waiting,
};

const EVERY: [AlertKind; 4] = [
    AlertKind::NeedsYou,
    AlertKind::Finished,
    AlertKind::Failed,
    AlertKind::Handoff,
];

fn token(digit: char) -> DeviceToken {
    DeviceToken::new(&digit.to_string().repeat(64)).unwrap()
}

struct Phones(Mutex<BTreeMap<String, WantedAlerts>>);

impl PhoneAlerts for Phones {
    fn set(&self, change: AlertChange<'_>, wanted: WantedAlerts) -> Result<(), AlertsRefused> {
        let mut phones = self.0.lock().unwrap();
        phones.insert(change.credential.to_owned(), wanted);
        Ok(())
    }

    fn forget(&self, change: AlertChange<'_>, _: Forgotten) -> Result<(), AlertsRefused> {
        self.0.lock().unwrap().remove(change.credential);
        Ok(())
    }

    fn forget_gone(
        &self,
        change: AlertChange<'_>,
        token: &DeviceToken,
    ) -> Result<(), AlertsRefused> {
        let mut phones = self.0.lock().unwrap();
        phones.retain(|phone, wanted| phone != change.credential || wanted.token != *token);
        Ok(())
    }

    fn kept(&self) -> Result<Vec<(String, WantedAlerts)>, AlertsRefused> {
        Ok(self.0.lock().unwrap().clone().into_iter().collect())
    }
}

#[derive(Default)]
struct World {
    now_ms: AtomicU64,
    sees: Mutex<Option<Moment>>,
    unreadable: Mutex<bool>,
    ends: Mutex<Option<AlertKind>>,
    answers: Mutex<VecDeque<Sent>>,
    sent: Mutex<Vec<PhoneAlert>>,
    arrives: Mutex<Option<Box<dyn FnOnce() + Send>>>,
}

impl Clock for World {
    fn unix_milliseconds(&self) -> u64 {
        self.now_ms.load(Ordering::SeqCst)
    }
}

#[async_trait]
impl PhoneSees for World {
    async fn moment(&self, _: &CredentialId) -> Result<Option<Moment>, Unreadable> {
        match *self.unreadable.lock().unwrap() {
            true => Err(Unreadable),
            false => Ok(self.sees.lock().unwrap().clone()),
        }
    }

    async fn ended(&self, _: &CredentialId, _: &str) -> Result<Option<AlertKind>, Unreadable> {
        Ok(*self.ends.lock().unwrap())
    }
}

#[async_trait]
impl SendsAlerts for World {
    async fn send(&self, alert: PhoneAlert) -> Sent {
        self.sent.lock().unwrap().push(alert);
        let arrives = self.arrives.lock().unwrap().take();
        if let Some(arrives) = arrives {
            arrives();
        }
        let answer = self.answers.lock().unwrap().pop_front();
        answer.unwrap_or(Sent::Done)
    }
}

struct Stage {
    world: Arc<World>,
    phones: Arc<Phones>,
    connected: Arc<Connected>,
    tells: TellsPhones,
}

fn wanted(kinds: &[AlertKind]) -> WantedAlerts {
    WantedAlerts {
        token: token('a'),
        service: PushService::Production,
        kinds: kinds.iter().copied().collect(),
    }
}

fn waits(all: &[(&str, &str)]) -> Moment {
    let one = |(chat, asked): &(&str, &str)| Waiting {
        chat: (*chat).to_owned(),
        asked: (*asked).to_owned(),
    };
    Moment {
        waiting: all.iter().map(one).collect(),
        ..Moment::default()
    }
}

fn runs(chats: &[&str]) -> Moment {
    Moment {
        running: chats.iter().map(|chat| (*chat).to_owned()).collect(),
        ..Moment::default()
    }
}

fn offered(ids: Option<&[&str]>) -> Moment {
    let ids = ids.map(|ids| ids.iter().map(|id| (*id).to_owned()).collect());
    Moment {
        offered: ids,
        ..Moment::default()
    }
}

impl Stage {
    fn asking_for(kinds: &[AlertKind]) -> Self {
        let world = Arc::new(World::default());
        *world.sees.lock().unwrap() = Some(Moment::default());
        let phones = BTreeMap::from([("phone".to_owned(), wanted(kinds))]);
        let phones = Arc::new(Phones(Mutex::new(phones)));
        let connected = Arc::new(Connected::default());
        let tells = TellsPhones::new(
            phones.clone(),
            connected.clone(),
            world.clone(),
            world.clone(),
            world.clone(),
        );
        Self {
            world,
            phones,
            connected,
            tells,
        }
    }

    fn new() -> Self {
        Self::asking_for(&EVERY)
    }

    async fn at(&mut self, now_ms: u64, sees: Moment) -> Vec<String> {
        *self.world.sees.lock().unwrap() = Some(sees);
        self.look(now_ms).await
    }

    async fn look(&mut self, now_ms: u64) -> Vec<String> {
        self.world.now_ms.store(now_ms, Ordering::SeqCst);
        self.tells.look().await;
        let sent = std::mem::take(&mut *self.world.sent.lock().unwrap());
        let said = |alert: PhoneAlert| format!("{:?} {}", alert.kind, alert.thing);
        sent.into_iter().map(said).collect()
    }

    fn answers(&self, answer: Sent) {
        self.world.answers.lock().unwrap().push_back(answer);
    }
}

const NOTHING: [&str; 0] = [];

#[tokio::test]
async fn spec_phonealerts_007_the_first_look_tells_nothing() {
    let mut stage = Stage::new();
    let all = Moment {
        running: BTreeSet::from(["b".to_owned()]),
        offered: Some(BTreeSet::from(["o".to_owned()])),
        ..waits(&[("a", "ask/1")])
    };
    assert_eq!(stage.at(0, all.clone()).await, NOTHING);
    assert_eq!(stage.at(1, all).await, NOTHING);
}

#[tokio::test]
async fn spec_phonealerts_007_what_newly_waits_is_told_once() {
    let mut stage = Stage::new();
    stage.look(0).await;
    let first = waits(&[("a", "ask/1")]);
    assert_eq!(stage.at(1, first.clone()).await, ["NeedsYou a/ask/1"]);
    assert_eq!(stage.at(2, first).await, NOTHING);
    let second = waits(&[("a", "ask/1"), ("a", "question/2")]);
    assert_eq!(stage.at(3, second).await, ["NeedsYou a/question/2"]);
}

#[tokio::test]
async fn spec_phonealerts_007_what_is_offered_is_told_once() {
    let mut stage = Stage::new();
    stage.at(0, offered(Some(&[]))).await;
    assert_eq!(stage.at(1, offered(Some(&["o"]))).await, ["Handoff o"]);
    assert_eq!(stage.at(2, offered(Some(&["o"]))).await, NOTHING);
}

#[tokio::test]
async fn spec_phonealerts_007_an_offer_list_that_can_not_be_read_tells_nothing() {
    let mut stage = Stage::new();
    stage.at(0, offered(None)).await;
    assert_eq!(stage.at(1, offered(Some(&["o"]))).await, NOTHING);
    assert_eq!(stage.at(2, offered(None)).await, NOTHING);
    assert_eq!(stage.at(3, offered(Some(&["o", "p"]))).await, ["Handoff p"]);
}

#[tokio::test]
async fn spec_phonealerts_007_only_what_was_asked_for_is_told() {
    let mut stage = Stage::asking_for(&[AlertKind::Failed]);
    stage.at(0, runs(&["b"])).await;
    *stage.world.ends.lock().unwrap() = Some(AlertKind::Finished);
    assert_eq!(stage.at(1, waits(&[("a", "ask/1")])).await, NOTHING);
    assert_eq!(stage.look(5_000).await, NOTHING);
}

fn connection(stage: &Stage, credential: &str) -> UntilItEnds {
    connection_to(&stage.connected, credential)
}

fn connection_to(connected: &Arc<Connected>, credential: &str) -> UntilItEnds {
    let socket = StandInConnection::with_room_for(1, &ConnectionIds::default());
    connected.opened(Opened {
        credential: CredentialId::new(credential).unwrap(),
        ..socket.opened("ada", "home")
    })
}

#[tokio::test]
async fn spec_phonealerts_008_a_connected_phone_is_left_alone() {
    let mut stage = Stage::new();
    stage.look(0).await;
    let open = connection(&stage, "phone");
    let first = waits(&[("a", "ask/1")]);
    assert_eq!(stage.at(1, first.clone()).await, NOTHING);
    drop(open);
    assert_eq!(stage.at(2, first).await, NOTHING);
    let second = waits(&[("a", "ask/2")]);
    assert_eq!(stage.at(3, second).await, ["NeedsYou a/ask/2"]);
}

#[tokio::test]
async fn spec_phonealerts_008_a_phone_is_here_until_its_last_connection_ends() {
    let stage = Stage::new();
    let phone = CredentialId::new("phone").unwrap();
    let other = connection(&stage, "other");
    assert!(!stage.connected.is_here(&phone));
    let first = connection(&stage, "phone");
    let second = connection(&stage, "phone");
    drop(first);
    assert!(stage.connected.is_here(&phone));
    drop(second);
    assert!(!stage.connected.is_here(&phone));
    drop(other);
}

#[tokio::test]
async fn spec_phonealerts_009_a_credential_that_ended_is_told_nothing() {
    let mut stage = Stage::new();
    stage.look(0).await;
    *stage.world.sees.lock().unwrap() = None;
    assert_eq!(stage.look(1).await, NOTHING);
    assert_eq!(stage.at(2, waits(&[("a", "ask/1")])).await, NOTHING);
}

#[tokio::test]
async fn spec_phonealerts_007_a_look_that_fails_loses_nothing() {
    let mut stage = Stage::new();
    stage.look(0).await;
    *stage.world.unreadable.lock().unwrap() = true;
    let first = waits(&[("a", "ask/1")]);
    assert_eq!(stage.at(1, first).await, NOTHING);
    *stage.world.unreadable.lock().unwrap() = false;
    assert_eq!(stage.look(2).await, ["NeedsYou a/ask/1"]);
}

#[tokio::test]
async fn spec_phonealerts_008_a_phone_that_connects_during_a_send_is_told_no_more() {
    for answer in [Sent::Done, Sent::Later(Duration::from_secs(30))] {
        let mut stage = Stage::new();
        stage.look(0).await;
        let here = Arc::new(Mutex::new(None));
        let (kept, connected) = (here.clone(), stage.connected.clone());
        let arrives = move || *kept.lock().unwrap() = Some(connection_to(&connected, "phone"));
        *stage.world.arrives.lock().unwrap() = Some(Box::new(arrives));
        stage.answers(answer);
        let both = waits(&[("a", "ask/1"), ("b", "ask/2")]);
        assert_eq!(stage.at(1, both.clone()).await, ["NeedsYou a/ask/1"]);
        here.lock().unwrap().take();
        assert_eq!(stage.at(60_000, both).await, NOTHING);
    }
}

#[tokio::test]
async fn spec_phonealerts_007_what_changes_during_a_send_holds_for_the_next() {
    type Change = fn(&World, &Phones);
    let changes: [(Change, &[&str]); 4] = [
        (|_, phones| phones.0.lock().unwrap().clear(), &[]),
        (|world, _| *world.sees.lock().unwrap() = None, &[]),
        (
            |world, _| *world.sees.lock().unwrap() = Some(waits(&[("a", "ask/1")])),
            &[],
        ),
        (
            |_, phones| {
                let other = WantedAlerts {
                    token: token('c'),
                    ..wanted(&EVERY)
                };
                phones.0.lock().unwrap().insert("phone".to_owned(), other);
            },
            &["b/ask/2 c"],
        ),
    ];
    for (change, then) in changes {
        let mut stage = Stage::new();
        stage.look(0).await;
        let (world, phones) = (stage.world.clone(), stage.phones.clone());
        *world.sees.lock().unwrap() = Some(waits(&[("a", "ask/1"), ("b", "ask/2")]));
        let kept = world.clone();
        *world.arrives.lock().unwrap() = Some(Box::new(move || change(&kept, &phones)));
        stage.tells.look().await;
        let sent = world.sent.lock().unwrap();
        let said = |one: &PhoneAlert| format!("{} {}", one.thing, &one.token.expose()[..1]);
        let said: Vec<_> = sent.iter().map(said).collect();
        assert_eq!(said[0], "a/ask/1 a");
        assert_eq!(said[1..], *then);
    }
}

#[tokio::test]
async fn spec_phonealerts_008_an_end_a_connected_phone_saw_is_not_told_once_it_left() {
    let mut stage = Stage::new();
    *stage.world.ends.lock().unwrap() = Some(AlertKind::Finished);
    stage.at(0, runs(&["a"])).await;
    let here = connection(&stage, "phone");
    assert_eq!(stage.at(1_000, runs(&[])).await, NOTHING);
    drop(here);
    assert_eq!(stage.look(3_000).await, NOTHING);
}

#[tokio::test]
async fn spec_phonealerts_007_a_look_that_fails_waits_before_the_next_and_keeps_the_end() {
    let mut stage = Stage::new();
    *stage.world.ends.lock().unwrap() = Some(AlertKind::Finished);
    stage.at(0, runs(&["a"])).await;
    stage.at(1_000, runs(&[])).await;
    *stage.world.unreadable.lock().unwrap() = true;
    stage.world.now_ms.store(5_000, Ordering::SeqCst);
    assert_eq!(stage.tells.look().await, Duration::from_secs(60));
    *stage.world.unreadable.lock().unwrap() = false;
    assert_eq!(stage.look(6_000).await, ["Finished a"]);
}

#[tokio::test]
async fn spec_phonealerts_010_a_chat_that_rests_is_told_once() {
    let mut stage = Stage::new();
    *stage.world.ends.lock().unwrap() = Some(AlertKind::Failed);
    stage.at(0, runs(&["a"])).await;
    assert_eq!(stage.at(1_000, runs(&[])).await, NOTHING);
    assert_eq!(stage.look(2_999).await, NOTHING);
    assert_eq!(stage.look(3_000).await, ["Failed a"]);
    assert_eq!(stage.look(9_000).await, NOTHING);
}

fn last_ended(chats: &[(&str, u64)]) -> Moment {
    let one = |(chat, at): &(&str, u64)| ((*chat).to_owned(), *at);
    Moment {
        ended: chats.iter().map(one).collect(),
        ..Moment::default()
    }
}

#[tokio::test]
async fn spec_phonealerts_010_a_turn_no_look_saw_running_is_told() {
    let mut stage = Stage::new();
    *stage.world.ends.lock().unwrap() = Some(AlertKind::Failed);
    stage.at(1_000, last_ended(&[("a", 500)])).await;
    let quick = last_ended(&[("a", 1_400), ("new", 1_500), ("opened", 700)]);
    assert_eq!(stage.at(2_000, quick.clone()).await, NOTHING);
    assert_eq!(stage.at(3_000, quick.clone()).await, NOTHING);
    assert_eq!(
        stage.at(4_000, quick.clone()).await,
        ["Failed a", "Failed new"]
    );
    assert_eq!(stage.at(9_000, quick).await, NOTHING);
}

#[tokio::test]
async fn spec_phonealerts_010_another_end_starts_the_rest_again() {
    let mut stage = Stage::new();
    *stage.world.ends.lock().unwrap() = Some(AlertKind::Finished);
    stage.at(0, last_ended(&[])).await;
    assert_eq!(stage.at(1_000, last_ended(&[("a", 900)])).await, NOTHING);
    let again = last_ended(&[("a", 2_400)]);
    assert_eq!(stage.at(2_500, again.clone()).await, NOTHING);
    assert_eq!(stage.at(3_000, again.clone()).await, NOTHING);
    assert_eq!(stage.at(4_500, again.clone()).await, ["Finished a"]);
    assert_eq!(stage.at(9_000, again).await, NOTHING);
}

#[tokio::test]
async fn spec_phonealerts_010_a_chat_that_goes_on_has_not_ended() {
    let mut stage = Stage::new();
    *stage.world.ends.lock().unwrap() = Some(AlertKind::Finished);
    stage.at(0, runs(&["a", "b"])).await;
    stage.at(1_000, runs(&[])).await;
    let goes_on = Moment {
        running: BTreeSet::from(["a".to_owned()]),
        ..waits(&[("b", "ask/1")])
    };
    assert_eq!(stage.at(1_500, goes_on.clone()).await, ["NeedsYou b/ask/1"]);
    assert_eq!(stage.at(5_000, goes_on).await, NOTHING);
    *stage.world.ends.lock().unwrap() = None;
    stage.at(6_000, runs(&[])).await;
    assert_eq!(stage.look(9_000).await, NOTHING);
}

#[tokio::test]
async fn spec_phonealerts_011_only_ids_go_out() {
    let mut stage = Stage::new();
    stage.look(0).await;
    *stage.world.sees.lock().unwrap() = Some(waits(&[("a", "ask/1")]));
    stage.world.now_ms.store(1, Ordering::SeqCst);
    stage.tells.look().await;
    let sent = PhoneAlert {
        token: token('a'),
        service: PushService::Production,
        kind: AlertKind::NeedsYou,
        chat: Some("a".to_owned()),
        thing: "a/ask/1".to_owned(),
    };
    assert_eq!(*stage.world.sent.lock().unwrap(), [sent]);
}

#[tokio::test]
async fn spec_phonealerts_011_an_id_that_is_not_plain_goes_as_its_fingerprint() {
    let mut stage = Stage::new();
    stage.look(0).await;
    let long = "x".repeat(300);
    let odd = waits(&[("a", "two words"), ("a", &long)]);
    let told = stage.at(1, odd).await;
    assert_eq!(told.len(), 2);
    for one in &told {
        let thing = one.strip_prefix("NeedsYou ").unwrap();
        assert_eq!(thing.len(), 64);
        assert!(thing.bytes().all(|byte| byte.is_ascii_hexdigit()));
    }
    assert_ne!(told[0], told[1]);
}

#[tokio::test]
async fn spec_phonealerts_012_what_was_not_sent_is_tried_again_while_true() {
    let mut stage = Stage::new();
    stage.look(0).await;
    stage.answers(Sent::Later(Duration::from_secs(30)));
    let two = waits(&[("a", "ask/1"), ("b", "ask/2")]);
    assert_eq!(stage.at(1_000, two.clone()).await, ["NeedsYou a/ask/1"]);
    assert_eq!(stage.at(30_999, two).await, NOTHING);
    let one = waits(&[("b", "ask/2")]);
    assert_eq!(stage.at(31_000, one).await, ["NeedsYou b/ask/2"]);
}

#[tokio::test]
async fn spec_keptjob_005_a_crash_while_telling_waits_before_the_next_try() {
    let mut stage = Stage::new();
    stage.look(0).await;
    *stage.world.arrives.lock().unwrap() = Some(Box::new(|| panic!("the answer can't be read")));
    let one = waits(&[("a", "ask/1")]);
    assert_eq!(stage.at(1_000, one.clone()).await, ["NeedsYou a/ask/1"]);
    assert_eq!(stage.at(10_999, one.clone()).await, NOTHING);
    assert_eq!(stage.at(11_000, one).await, ["NeedsYou a/ask/1"]);
}

#[tokio::test]
async fn spec_phonealerts_008_what_came_while_connected_is_not_told_after_a_failed_send() {
    let mut stage = Stage::new();
    stage.at(0, Moment::default()).await;
    stage.answers(Sent::Later(Duration::from_secs(30)));
    let first = ("c1", "t1/p1");
    assert_eq!(stage.at(1_000, waits(&[first])).await.len(), 1);
    let both = [first, ("c2", "t2/p2")];
    let here = connection(&stage, "phone");
    assert!(stage.at(2_000, waits(&both)).await.is_empty());
    drop(here);
    assert!(stage.at(3_000, waits(&both)).await.is_empty());
    assert!(stage.at(40_000, waits(&both)).await.is_empty());
}

#[tokio::test]
async fn spec_phonealerts_012_a_phone_that_can_not_be_told_holds_up_no_other() {
    let mut stage = Stage::new();
    let mut other = wanted(&EVERY);
    other.token = token('b');
    let kept = stage
        .phones
        .0
        .lock()
        .unwrap()
        .insert("second".to_owned(), other);
    assert_eq!(kept, None);
    stage.look(0).await;
    let first = waits(&[("a", "ask/1")]);
    let later = Sent::Later(Duration::from_secs(30));
    stage.answers(later);
    assert_eq!(stage.at(1_000, first).await.len(), 2);
    stage.answers(later);
    assert_eq!(stage.look(31_000).await.len(), 1);
    assert_eq!(stage.look(90_999).await, NOTHING);
    assert_eq!(stage.look(91_000).await.len(), 1);
    assert_eq!(stage.look(200_000).await, NOTHING);
}

#[tokio::test]
async fn spec_phonealerts_012_an_end_that_was_not_sent_is_tried_again() {
    let mut stage = Stage::new();
    *stage.world.ends.lock().unwrap() = Some(AlertKind::Finished);
    stage.at(0, runs(&["a"])).await;
    stage.at(1_000, runs(&[])).await;
    stage.answers(Sent::Later(Duration::from_secs(30)));
    assert_eq!(stage.look(3_000).await, ["Finished a"]);
    assert_eq!(stage.look(33_000).await, ["Finished a"]);
    assert_eq!(stage.look(66_000).await, NOTHING);
}

#[tokio::test]
async fn spec_phonealerts_012_a_phone_apple_does_not_know_is_forgotten() {
    let mut stage = Stage::new();
    stage.look(0).await;
    stage.answers(Sent::PhoneGone);
    let two = waits(&[("a", "ask/1"), ("b", "ask/2")]);
    assert_eq!(stage.at(1, two).await, ["NeedsYou a/ask/1"]);
    assert!(stage.phones.0.lock().unwrap().is_empty());
}

#[tokio::test]
async fn spec_phonealerts_012_what_is_not_offered_is_dropped() {
    let mut stage = Stage::new();
    stage.look(0).await;
    stage.answers(Sent::Done);
    let first = waits(&[("a", "ask/1")]);
    assert_eq!(stage.at(1, first.clone()).await, ["NeedsYou a/ask/1"]);
    assert_eq!(stage.at(60_000, first).await, NOTHING);
}

struct Changes(tokio::sync::mpsc::UnboundedReceiver<()>);

#[async_trait]
impl SomethingChanged for Changes {
    async fn next(&mut self) {
        if self.0.recv().await.is_none() {
            std::future::pending::<()>().await;
        }
    }
}

#[tokio::test(start_paused = true)]
async fn spec_phonealerts_007_a_change_is_looked_at_at_once_and_a_missed_one_within_a_minute() {
    let stage = Stage::new();
    let (change, changes) = tokio::sync::mpsc::unbounded_channel();
    let world = stage.world.clone();
    let mut tells = stage.tells;
    let running = tokio::spawn(async move { tells.run(&mut Changes(changes)).await });
    let sent = || world.sent.lock().unwrap().len();
    let shows = |asked| *world.sees.lock().unwrap() = Some(waits(&[("a", asked)]));
    let moments = |ms| nessa_timer::clock::sleep(Duration::from_millis(ms));
    moments(5_000).await;
    shows("ask/1");
    change.send(()).unwrap();
    moments(10).await;
    assert_eq!(sent(), 1);
    shows("ask/2");
    change.send(()).unwrap();
    moments(10).await;
    assert_eq!(sent(), 1);
    moments(1_000).await;
    assert_eq!(sent(), 2);
    shows("ask/3");
    moments(61_000).await;
    assert_eq!(sent(), 3);
    running.abort();
}
