use std::sync::{Arc, Mutex};

use nessa_agent_domain::agent_execution::prompts::{ViewId, ViewVersion};
use nessa_contract_machines::methods::{
    MessagesFindPeople, MessagesGetAccess, MessagesGetPerson, MessagesList, MessagesListTalks,
    MessagesSend,
};
use nessa_conversation::application::ConversationCaller;
use nessa_gateway_frame::testing::{ask, owner, person, Happened, Said};
use nessa_gateway_frame::Caller;
use nessa_gateway_messages::{CardDoor, Cards, MessagesArea, NotAsked, Pressed, Sending};
use nessa_messages::{
    Address, Behind, Chat, File, From, Library, Message, Missing, Moment, NotKept, NotSent, Order,
    Orders, Outcome, Part, Person, Picture, PictureKind, Reaction, ReactionKind, Refused, Sender,
    Standing, Stood, Which,
};
use nessa_protocol::protocol::LISTED_ROOM_BYTES;
use nessa_session_view::domain::ConversationId;
use serde_json::{json, Value};

const NUMBER: &str = "+16045550142";

#[derive(Default)]
struct Pretend {
    photo: usize,
    missing: Option<Missing>,
    fails: Option<Refused>,
    long: bool,
    heavy: Option<char>,
    asked: Mutex<Vec<Which>>,
}

fn at(minute: i64) -> Moment {
    Moment {
        unix_ms: minute * 60_000,
        here: format!("Wed 2026-12-30 09:{minute:02}"),
    }
}

fn message(minute: i64, from: From, text: &str) -> Message {
    Message {
        id: format!("m{minute}"),
        chat: "c1".to_owned(),
        chat_name: "Mia Chen".to_owned(),
        from,
        at: at(minute),
        text: text.to_owned(),
        unread: false,
        reaction: None,
        files: Vec::new(),
    }
}

impl Pretend {
    fn many(&self) -> usize {
        if self.long {
            53
        } else {
            1
        }
    }

    fn ready(&self) -> Result<(), Refused> {
        self.fails.clone().map_or(Ok(()), Err)
    }
}

impl Library for Pretend {
    fn missing(&self) -> Result<Option<Missing>, Refused> {
        Ok(self.missing)
    }

    fn people(&self, words: &str, most: usize) -> Result<(Vec<Person>, bool), Refused> {
        self.ready()?;
        assert_eq!((words, most), ("mia", 20));
        let address = Address {
            address: NUMBER.to_owned(),
            label: Some("mobile".to_owned()),
        };
        let addresses = vec![address; self.many()];
        let mia = Person {
            name: "Mia Chen".to_owned(),
            addresses,
            last: Some(at(5)),
        };
        Ok((vec![mia], true))
    }

    fn behind(&self, address: &str) -> Result<Behind, Refused> {
        self.ready()?;
        assert_eq!(address, NUMBER);
        let picture = Picture {
            kind: PictureKind::Png,
            bytes: b"cat".repeat(self.photo.max(1)),
        };
        let name = self.heavy.map(|letter| letter.to_string().repeat(300));
        Ok(Behind {
            names: vec![name.unwrap_or("Mia Chen".to_owned()); self.many()],
            picture: Some(picture),
        })
    }

    fn chats(
        &self,
        words: Option<&str>,
        unread: bool,
        most: usize,
    ) -> Result<(Vec<Chat>, bool), Refused> {
        self.ready()?;
        assert_eq!((words, unread, most), (Some("mia"), true, 1));
        let file = File {
            name: "cat.heic".to_owned(),
            path: None,
        };
        let mut newest = message(5, From::Me, &"é".repeat(if self.long { 300 } else { 3 }));
        newest.files = vec![file; self.many()];
        let mia = Chat {
            id: "c1".to_owned(),
            name: "Mia Chen".to_owned(),
            group: false,
            people: vec![(NUMBER.to_owned(), None); self.many()],
            unread: 2,
            last: Some(at(5)),
            newest: Some(newest),
        };
        Ok((vec![mia], false))
    }

    fn messages(&self, which: &Which) -> Result<Part<Message>, Refused> {
        self.ready()?;
        self.asked.lock().unwrap().push(which.clone());
        let mia = From::Them {
            address: NUMBER.to_owned(),
            name: Some("Mia Chen".to_owned()),
        };
        let long = "é".repeat(20_000);
        let items = if let Some(letter) = self.heavy {
            let heavy = letter.to_string().repeat(20_000);
            let mut one = message(1, mia, &heavy);
            one.chat_name.clone_from(&heavy);
            one.from = From::Them {
                address: NUMBER.to_owned(),
                name: Some(heavy.clone()),
            };
            let file = File {
                name: heavy,
                path: Some("/a".repeat(500)),
            };
            one.files = vec![file; 60];
            vec![one]
        } else if self.long {
            let file = File {
                name: "cat.heic".to_owned(),
                path: None,
            };
            let one = |minute| {
                let mut one = message(minute, From::Me, &long);
                one.files = vec![file.clone(); self.many()];
                one
            };
            (0..60).rev().map(one).collect()
        } else {
            let mut picture = message(1, mia.clone(), "Look");
            picture.unread = true;
            picture.files = vec![File {
                name: "cat.heic".to_owned(),
                path: None,
            }];
            let mut loved = message(2, From::Me, "");
            loved.reaction = Some(Reaction {
                kind: ReactionKind::Loved,
                emoji: None,
                to: "m1".to_owned(),
            });
            vec![loved, picture]
        };
        Ok(Part {
            items,
            next: Some("m0".to_owned()),
        })
    }
}

fn area(library: Pretend) -> (MessagesArea, Arc<Pretend>) {
    let library = Arc::new(library);
    let area = MessagesArea {
        library: Arc::clone(&library) as Arc<dyn Library>,
        program: Some("/Nessa/nessa".into()),
        sending: sending(&Arc::default()),
        door: Arc::new(Deck::default()),
    };
    (area, library)
}

#[derive(Default)]
struct Phone {
    ends: Mutex<Vec<Outcome>>,
    sent: Mutex<Vec<(String, String)>>,
    stands: Mutex<Vec<Standing>>,
    kept: Mutex<Vec<(Order, Option<Outcome>)>>,
    forgets: bool,
}

impl Sender for Phone {
    fn send(&self, to: &str, text: &str) -> Outcome {
        self.sent.lock().unwrap().push((to.into(), text.into()));
        self.ends.lock().unwrap().pop().unwrap_or(Outcome::Sent)
    }
}

const CHAT: &str = "0190b36c-0000-7000-8000-000000000001";
const CARD: &str = "0123456789abcdef0123456789abcdef";

#[derive(Default)]
struct Deck {
    shut: bool,
}

#[async_trait::async_trait]
impl CardDoor for Deck {
    async fn open(
        &self,
        method: &'static str,
        caller: &Caller,
        chat: &ConversationId,
        request_id: String,
    ) -> Result<ConversationCaller, &'static str> {
        assert_eq!((method, chat.to_string().as_str()), ("messages.send", CHAT));
        if self.shut {
            return Err("not_allowed");
        }
        Ok(ConversationCaller::signed_in(caller.session(), request_id))
    }
}

#[async_trait::async_trait]
impl Cards for Deck {
    async fn begin(
        &self,
        pressed: Pressed,
        by: ConversationCaller,
        orders: Arc<dyn Orders>,
        now: u64,
    ) -> Result<(Order, Standing), NotAsked> {
        assert_eq!(Some(pressed.view), ViewId::read(CARD));
        assert_eq!(Some(pressed.version), ViewVersion::read("1.0"));
        let order = Order {
            id: format!("{CARD}:1"),
            chat: CHAT.to_owned(),
            who: by.answerer().as_str().to_owned(),
            to: NUMBER.to_owned(),
            text: pressed.words,
        };
        let standing = orders.begin(&order, now).await?;
        Ok((order, standing))
    }
}

fn sending(phone: &Arc<Phone>) -> Sending {
    Sending::new(phone.clone(), phone.clone(), Arc::new(Deck::default()))
}

fn pressing(text: &str) -> Value {
    json!({
        "requestId": "press", "sessionId": CHAT, "viewId": CARD, "version": "1.0", "text": text,
    })
}

#[async_trait::async_trait]
impl Orders for Phone {
    async fn stood(&self, _: &str, _: &str) -> Result<Stood, NotKept> {
        unreachable!("the chat asks, not the call")
    }

    async fn forget(&self, _: &str) -> Result<(), NotKept> {
        unreachable!("the chat asks, not the call")
    }

    async fn begin(&self, order: &Order, _: u64) -> Result<Standing, NotKept> {
        self.kept.lock().unwrap().push((order.clone(), None));
        Ok(self.stands.lock().unwrap().pop().unwrap_or(Standing::Go))
    }

    async fn ended(&self, order: &Order, outcome: &Outcome, _: u64) -> Result<(), NotKept> {
        let mut kept = self.kept.lock().unwrap();
        kept.push((order.clone(), Some(outcome.clone())));
        if self.forgets {
            return Err(NotKept("the disk is full".into()));
        }
        Ok(())
    }
}

#[tokio::test]
async fn spec_messages_019_a_text_goes_out_as_given_and_is_written_down_before_and_after() {
    let phone = Arc::new(Phone::default());
    let (mut area, _) = area(Pretend::default());
    area.sending = sending(&phone);
    let text = " On my \"way\"\n🚲 ";
    let params = pressing(text);
    let me = me();
    let ask = || ask::<MessagesSend>(&area, &me, params.clone());
    let answered = ask().await.unwrap();
    assert_eq!(answered["outcome"], "sent");
    let went = vec![(NUMBER.to_owned(), text.to_owned())];
    assert_eq!(*phone.sent.lock().unwrap(), went);
    let kept = phone.kept.lock().unwrap().clone();
    let order = &kept[0].0;
    assert_eq!(
        (order.id.clone(), order.who.as_str()),
        (format!("{CARD}:1"), "person")
    );
    assert_eq!(
        kept,
        [(order.clone(), None), (order.clone(), Some(Outcome::Sent))]
    );

    for (standing, said) in [
        (
            Standing::Sent {
                words: "On my way".into(),
            },
            json!({"outcome": "sent", "text": "On my way"}),
        ),
        (
            Standing::Unknown,
            json!({"outcome": "unknown", "text": text}),
        ),
    ] {
        phone.stands.lock().unwrap().push(standing);
        assert_eq!(ask().await, Ok(said));
    }
    assert_eq!(*phone.sent.lock().unwrap(), went);
}

#[tokio::test]
async fn spec_messages_019_a_refusal_says_what_stood_in_the_way() {
    let phone = Arc::new(Phone::default());
    let (mut area, _) = area(Pretend::default());
    area.sending = sending(&phone);
    let params = pressing("Hi");
    for (not, details) in [
        (
            NotSent::NotOnThisComputer,
            json!({"why": "not_on_this_computer"}),
        ),
        (
            NotSent::WaitsForTheirYes,
            json!({"why": "waits_for_their_yes"}),
        ),
        (NotSent::NotAllowed, json!({"why": "not_allowed"})),
        (
            NotSent::Failed("no such person".into()),
            json!({"why": "failed", "reason": "no such person"}),
        ),
    ] {
        phone.ends.lock().unwrap().push(Outcome::NotSent(not));
        assert_eq!(
            ask::<MessagesSend>(&area, &me(), params.clone()).await,
            refused("messages_not_sent", Some(details))
        );
    }
}

#[tokio::test]
async fn spec_messages_019_an_end_that_was_not_written_down_is_unknown() {
    let phone = Arc::new(Phone {
        forgets: true,
        ..Phone::default()
    });
    let (mut area, _) = area(Pretend::default());
    area.sending = sending(&phone);
    let answered = ask::<MessagesSend>(&area, &me(), pressing("Hi")).await;
    assert_eq!(answered.unwrap()["outcome"], "unknown");
}

#[tokio::test]
async fn spec_messages_019_nothing_is_sent_for_someone_the_chat_does_not_let_in() {
    let phone = Arc::new(Phone::default());
    let (mut area, _) = area(Pretend::default());
    area.sending = sending(&phone);
    area.door = Arc::new(Deck { shut: true });
    let answered = ask::<MessagesSend>(&area, &me(), pressing("Hi")).await;
    assert_eq!(answered, refused("not_allowed", None));
    let mut odd = pressing("Hi");
    odd["viewId"] = json!("card");
    let answered = ask::<MessagesSend>(&area, &me(), odd).await;
    assert_eq!(answered, refused("invalid_request", None));
    assert!(phone.kept.lock().unwrap().is_empty());
}

fn me() -> Caller {
    owner(person("person", "home"))
}

fn refused(code: &'static str, details: Option<Value>) -> Result<Value, Said> {
    Err((Happened::Nothing, code, details))
}

#[tokio::test]
async fn spec_messages_001_access_names_what_is_missing_and_whom_to_let_in() {
    for (missing, said) in [
        (None, json!({})),
        (
            Some(Missing::FullDiskAccess),
            json!({ "missing": "full_disk_access", "program": "/Nessa/nessa" }),
        ),
        (Some(Missing::Mac), json!({ "missing": "mac" })),
        (Some(Missing::Messages), json!({ "missing": "messages" })),
    ] {
        let (area, _) = area(Pretend {
            missing,
            ..Pretend::default()
        });
        let answer = ask::<MessagesGetAccess>(&area, &me(), json!({})).await;
        assert_eq!(answer.unwrap(), said);
    }
}

#[tokio::test]
async fn spec_messages_001_every_other_call_says_what_is_missing() {
    let (area, _) = area(Pretend {
        fails: Some(Refused::NotReady(Missing::FullDiskAccess)),
        ..Pretend::default()
    });
    let missing = refused(
        "messages_not_ready",
        Some(json!({ "missing": "full_disk_access" })),
    );
    let people = ask::<MessagesFindPeople>(&area, &me(), json!({ "text": "mia" })).await;
    assert_eq!(people, missing);
    let chats = ask::<MessagesListTalks>(&area, &me(), json!({})).await;
    assert_eq!(chats, missing);
    assert_eq!(ask::<MessagesList>(&area, &me(), json!({})).await, missing);
    let person = ask::<MessagesGetPerson>(&area, &me(), json!({ "address": NUMBER })).await;
    assert_eq!(person, missing);
}

#[tokio::test]
async fn spec_messages_012_people_chats_and_messages_are_told_whole() {
    let (area, _) = area(Pretend::default());
    let last = json!({ "unixMs": 300_000, "here": "Wed 2026-12-30 09:05" });
    let people = ask::<MessagesFindPeople>(&area, &me(), json!({ "text": " mia " })).await;
    let addresses = json!([{ "address": NUMBER, "label": "mobile" }]);
    let mia = json!({ "name": "Mia Chen", "addresses": addresses, "last": last });
    assert_eq!(people.unwrap(), json!({ "items": [mia], "complete": true }));

    let which = json!({ "text": " mia ", "unread": true, "limit": 1 });
    let chats = ask::<MessagesListTalks>(&area, &me(), which).await;
    let newest = json!({
        "messageId": "m5", "talkId": "c1", "talkName": "Mia Chen", "fromMe": true,
        "at": last, "text": "ééé", "unread": false, "files": [{ "name": "cat.heic" }],
    });
    let chat = json!({
        "talkId": "c1", "name": "Mia Chen", "group": false,
        "people": [{ "address": NUMBER }], "unread": 2, "last": last, "newest": newest,
    });
    assert_eq!(
        chats.unwrap(),
        json!({ "items": [chat], "complete": false })
    );

    let listed = ask::<MessagesList>(&area, &me(), json!({})).await.unwrap();
    let at = |ms: u64, here: &str| json!({ "unixMs": ms, "here": here });
    let picture = json!({
        "messageId": "m1", "talkId": "c1", "talkName": "Mia Chen", "fromMe": false,
        "from": { "address": NUMBER, "name": "Mia Chen" },
        "at": at(60_000, "Wed 2026-12-30 09:01"), "text": "Look", "unread": true,
        "files": [{ "name": "cat.heic" }],
    });
    let loved = json!({
        "messageId": "m2", "talkId": "c1", "talkName": "Mia Chen", "fromMe": true,
        "at": at(120_000, "Wed 2026-12-30 09:02"), "text": "", "unread": false,
        "reaction": { "kind": "loved", "to": "m1" }, "files": [],
    });
    assert_eq!(listed, json!({ "items": [picture, loved], "next": "m0" }));
}

#[tokio::test]
async fn spec_messages_012_what_does_not_fit_is_asked_for_next() {
    let (area, _) = area(Pretend {
        long: true,
        ..Pretend::default()
    });
    let listed = ask::<MessagesList>(&area, &me(), json!({ "limit": 60 }))
        .await
        .unwrap();
    let items = listed["items"].as_array().unwrap();
    assert!((1..60).contains(&items.len()), "{}", items.len());
    assert_eq!(items.last().unwrap()["messageId"], "m59");
    assert_eq!(listed["next"], items[0]["messageId"]);
    assert_eq!(items[0]["text"].as_str().unwrap().chars().count(), 16_384);
    assert_eq!(items[0]["cut"], true);
    assert_eq!(items[0]["files"].as_array().unwrap().len(), 50);
    assert_eq!(items[0]["moreFiles"], 3);

    let words = json!({ "text": "mia" });
    let people = ask::<MessagesFindPeople>(&area, &me(), words)
        .await
        .unwrap();
    let mia = &people["items"][0];
    assert_eq!(mia["addresses"].as_array().unwrap().len(), 50);
    assert_eq!(mia["moreAddresses"], 3);

    let which = json!({ "text": " mia ", "unread": true, "limit": 1 });
    let talks = ask::<MessagesListTalks>(&area, &me(), which).await.unwrap();
    let mia = &talks["items"][0];
    assert_eq!(mia["people"].as_array().unwrap().len(), 50);
    assert_eq!(mia["morePeople"], 3);
    let newest = &mia["newest"];
    assert_eq!(newest["text"], "é".repeat(200));
    assert_eq!(newest["cut"], true);
    assert_eq!(newest["files"].as_array().unwrap().len(), 1);
    assert_eq!(newest["moreFiles"], 52);
}

#[tokio::test]
async fn spec_messages_008_the_heaviest_message_never_hides_the_ones_before_it() {
    for letter in ['🎂', '\u{1}', '"'] {
        let (area, _) = area(Pretend {
            heavy: Some(letter),
            ..Pretend::default()
        });
        let listed = ask::<MessagesList>(&area, &me(), json!({})).await.unwrap();
        let one = &listed["items"][0];
        assert_eq!((&one["cut"], &listed["next"]), (&json!(true), &json!("m0")));
        assert!(one["text"].as_str().unwrap().chars().count() > 5_000);
        let files = one["files"].as_array().unwrap().len() as u64;
        assert!(files > 0);
        assert_eq!(one["moreFiles"], 60 - files);
    }
}

#[tokio::test]
async fn spec_messages_018_a_number_is_told_with_its_name_and_picture() {
    for (long, names) in [(false, 1), (true, 5)] {
        let (area, _) = area(Pretend {
            long,
            ..Pretend::default()
        });
        let asked = json!({ "address": format!(" {NUMBER} ") });
        let person = ask::<MessagesGetPerson>(&area, &me(), asked).await;
        let picture = json!({ "kind": "png", "data": "Y2F0" });
        let names = vec!["Mia Chen"; names];
        assert_eq!(
            person.unwrap(),
            json!({ "names": names, "complete": !long, "picture": picture })
        );
    }
    let (blank, library) = area(Pretend::default());
    let odd = ask::<MessagesGetPerson>(&blank, &me(), json!({ "address": "  " })).await;
    assert_eq!(odd, refused("invalid_request", None));
    assert!(library.asked.lock().unwrap().is_empty());
    let (unread, _) = area(Pretend {
        fails: Some(Refused::Failed("Contacts".into())),
        ..Pretend::default()
    });
    let person = ask::<MessagesGetPerson>(&unread, &me(), json!({ "address": NUMBER })).await;
    let failed = refused("messages_failed", Some(json!({ "reason": "Contacts" })));
    assert_eq!(person, failed);
}

#[tokio::test]
async fn spec_messages_018_a_picture_too_large_for_the_answer_never_takes_the_names_with_it() {
    for (photo, told) in [(13_900, true), (14_000, false), (80_000, false)] {
        let (area, _) = area(Pretend {
            photo,
            heavy: Some('\u{1}'),
            long: true,
            ..Pretend::default()
        });
        let asked = json!({ "address": NUMBER });
        let person = ask::<MessagesGetPerson>(&area, &me(), asked).await.unwrap();
        assert_eq!(person["names"].as_array().unwrap().len(), 5);
        assert_eq!(person.get("picture").is_some(), told);
        assert!(person.to_string().len() <= LISTED_ROOM_BYTES);
    }
}

#[tokio::test]
async fn spec_messages_013_a_request_that_makes_no_sense_asks_nothing() {
    let (area, library) = area(Pretend::default());
    let odd = refused("invalid_request", None);
    for params in [
        json!({ "limit": 0 }),
        json!({ "limit": 201 }),
        json!({ "with": "  " }),
        json!({ "text": "" }),
        json!({ "since": "2026-02-30" }),
        json!({ "until": "2026-12-30T09:15" }),
    ] {
        assert_eq!(ask::<MessagesList>(&area, &me(), params).await, odd);
    }
    let wordless = json!({ "text": "  " });
    assert_eq!(ask::<MessagesListTalks>(&area, &me(), wordless).await, odd);
    assert!(library.asked.lock().unwrap().is_empty());

    for (why, said) in [
        (Refused::NoSuchMessage, odd),
        (Refused::NobodyFound, refused("messages_nobody_found", None)),
        (
            Refused::Failed("a".repeat(700)),
            refused(
                "messages_failed",
                Some(json!({ "reason": "a".repeat(600) })),
            ),
        ),
    ] {
        let area = self::area(Pretend {
            fails: Some(why),
            ..Pretend::default()
        });
        assert_eq!(ask::<MessagesList>(&area.0, &me(), json!({})).await, said);
    }
}
