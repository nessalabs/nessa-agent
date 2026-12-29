use crate::{
    chats::{card, signed_in, Both, TheirBox},
    folders::folder_runs,
    support::*,
};
use nessa_away::{
    application::{chats::AddCopy, AwayRecords, ChatRecords},
    domain::{
        AwayError, Between, CameBack, ChatRecord, ChatRuns, Giver, HandedChat, ReceivedChat, Seat,
        Wish,
    },
    infrastructure::{AwayThreads, MovedChats},
    presentation::ChatPlacesArea,
};
use nessa_away_core::{ChatPlace, Work};
use nessa_contract_machines::methods::SessionPlacesList;
use nessa_conversation::application::{ConversationPlaces, OtherMachines, PlacementError};
use nessa_conversation_core::ConversationId;
use nessa_gateway_frame::testing::ask;
use serde_json::{json, Value};
use std::{
    fs,
    sync::{atomic::Ordering, Arc},
};

const WISHES: [Wish; 3] = [Wish::Nothing, Wish::Cancel, Wish::TakeBack];
const SEATS: [Seat; 4] = [Seat::Held, Seat::Open, Seat::Returning, Seat::Shut];

fn between() -> Between {
    Between {
        invitation: "an-invitation".into(),
        giver: "user_saurav".into(),
        receiver: "user_alex".into(),
        name: "Alex".into(),
    }
}

fn handed(wish: Wish, before: Option<(ChatPlace, String)>) -> ChatRuns {
    let came_back = before.as_ref().map(|_| CameBack {
        parcel: "a-parcel".into(),
        is_saved: wish == Wish::Nothing,
    });
    let handed = HandedChat::restored(between(), Giver::restored(wish), came_back, before);
    ChatRuns::HandedTo(handed.unwrap())
}

fn received(seat: Seat) -> ChatRuns {
    ChatRuns::Received(ReceivedChat {
        between: between(),
        seat,
        project: Some("a-project".into()),
    })
}

fn all() -> Vec<ChatRuns> {
    let was_away = ChatPlace::restored(Work::Home, 2).unwrap();
    let handed_off = WISHES.into_iter().flat_map(|wish| {
        [
            handed(wish, None),
            handed(wish, Some((was_away, THEIRS.into()))),
        ]
    });
    handed_off.chain(SEATS.map(received)).collect()
}

fn saved(records: &dyn ChatRecords, runs: ChatRuns) -> ChatRecord {
    let record = ChatRecord::new(THREAD, runs, "owner");
    records.save(&record).unwrap();
    record
}

#[tokio::test]
async fn spec_handover_015_only_an_open_one_runs() {
    let both = Both::new().await;
    let places = MovedChats::new(both.records.clone());
    let chat = ConversationId::new(THREAD).unwrap();
    for runs in all() {
        let is_open = runs == received(Seat::Open);
        saved(both.records.as_ref(), runs);
        let may = places.read(&chat).await;
        let told = if is_open {
            Ok(())
        } else {
            Err(PlacementError::Moved)
        };
        assert_eq!(may, told);
    }
}

#[tokio::test]
async fn spec_handover_015_it_moves_to_no_machine() {
    let both = Both::new().await;
    let area = ChatPlacesArea {
        moves: both.moves.clone(),
        folders: folder_runs(&both, Arc::default()),
    };
    for runs in all() {
        let record = saved(both.records.as_ref(), runs);
        for moved in [
            both.moves.leave(THREAD, THEIRS, "owner").await,
            both.moves.come_home(THREAD, "owner").await,
            both.moves.go_on(THREAD).await,
        ] {
            assert!(matches!(moved, Err(AwayError::Stays(_))), "{moved:?}");
        }
        both.moves.look().await;
        assert_eq!(both.moves.read(THREAD), Ok(Some(record)));
        let list = ask::<SessionPlacesList>(&area, &signed_in("owner"), json!({})).await;
        assert_eq!(list, Ok(json!({ "items": [], "complete": true })));
    }
    assert!(AwayRecords::read(&both.world.records(), THREAD)
        .unwrap()
        .is_none());
    assert_eq!(both.world.cloud.far.asked("sessionCopies.add").len(), 0);
}

fn order(method: &str) -> Value {
    let mut order = json!({ "requestId": "a-request", "sessionId": THREAD, "trip": 3 });
    if method == "sessionCopies.delete" {
        order.as_object_mut().unwrap().remove("trip");
    }
    order
}

#[tokio::test]
async fn spec_handover_015_no_machine_orders_it() {
    let both = Both::new().await;
    let there: &TheirBox = &both.there;
    for runs in all() {
        let record = saved(there.records.as_ref(), runs);
        for method in [
            "sessionCopies.open",
            "sessionCopies.close",
            "sessionCopies.pack",
        ] {
            let answer = there
                .asked(&signed_in("owner"), method, order(method))
                .await;
            assert!(answer.is_err(), "{method}: {answer:?}");
        }
        let copy = AddCopy {
            chat: THREAD.into(),
            trip: 3,
            project: "default".into(),
            card: card("a-model"),
        };
        let between_people = "this chat is handed between people, not between machines";
        let added = there.area.copies.add(&copy, "owner").await;
        assert_eq!(added, Err(AwayError::Refused(between_people.into())));
        let deletes = "sessionCopies.delete";
        let answer = there
            .asked(&signed_in("owner"), deletes, order(deletes))
            .await;
        assert!(answer.is_ok(), "{answer:?}");
        there.area.copies.forget_deleted().await;
        assert!(!there.side.deleted.load(Ordering::SeqCst));
        let kept = ChatRecords::read(there.records.as_ref(), THREAD);
        assert_eq!(kept, Ok(Some(record)));
    }
}

#[tokio::test]
async fn spec_handover_015_the_record_is_read_back_as_it_was() {
    let both = Both::new().await;
    for runs in all() {
        let is_mine = matches!(runs, ChatRuns::HandedTo(_));
        let record = saved(both.records.as_ref(), runs);
        assert_eq!(record.began_here(), is_mine);
        let kept = ChatRecords::read(both.records.as_ref(), THREAD);
        assert_eq!(kept, Ok(Some(record)));
    }
    let away = ChatPlace::restored(Work::There, 1).unwrap();
    let before = Some((away, THEIRS.to_owned()));
    let handed_while_away = HandedChat::restored(between(), Giver::new(), None, before);
    assert_eq!(handed_while_away, None);
}

#[tokio::test]
async fn spec_handover_015_a_chat_that_was_on_a_box_moves_again_afterwards() {
    let both = Both::new().await;
    both.goes().await;
    both.comes_back().await;
    let threads = AwayThreads::new(both.world.aways.clone(), both.records.clone());
    let chat = ConversationId::new(THREAD).unwrap();
    let folder = threads.own_folder(&chat).unwrap().unwrap();
    let record = both.moves.read(THREAD).unwrap().unwrap();
    let ChatRuns::Ours { place, machine } = record.runs.clone() else {
        panic!("{record:?}");
    };
    let mut given = record.clone();
    given.runs = handed(Wish::Nothing, Some((place, machine)));
    ChatRecords::save(both.records.as_ref(), &given).unwrap();
    assert_eq!(threads.own_folder(&chat).unwrap(), Some(folder.clone()));
    assert!(fs::exists(folder).unwrap());

    let given = both.moves.read(THREAD).unwrap().unwrap();
    assert_eq!(given.boxes, record.boxes);
    let ChatRuns::HandedTo(was) = &given.runs else {
        panic!("{given:?}");
    };
    let (place, machine) = was.before().cloned().unwrap();
    let mut back = given.clone();
    back.runs = ChatRuns::Ours { place, machine };
    ChatRecords::save(both.records.as_ref(), &back).unwrap();
    both.goes().await;
}

#[tokio::test]
async fn a_record_saved_before_the_kinds_for_people_is_still_read() {
    let both = Both::new().await;
    let place = ChatPlace::restored(Work::There, 1).unwrap();
    let machine = THEIRS.to_owned();
    saved(both.records.as_ref(), ChatRuns::Ours { place, machine });
    let at = both.world.dir.path().join("nessa/chats");
    let file = at.join(format!("{THREAD}.json"));
    let mut kept: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    let ours = json!({ "ours": { "place": "home", "trips": 2, "machine": THEIRS } });
    kept["runs"] = ours;
    fs::write(&file, serde_json::to_vec(&kept).unwrap()).unwrap();
    let read = both.moves.read(THREAD).unwrap().unwrap();
    let place = ChatPlace::restored(Work::Home, 2).unwrap();
    let machine = THEIRS.to_owned();
    assert_eq!(read.runs, ChatRuns::Ours { place, machine });

    let runs = handed(Wish::Nothing, Some((place, THEIRS.to_owned())));
    let record = saved(both.records.as_ref(), runs);
    let kept = fs::read_to_string(&file).unwrap();
    let older = kept.replace("\"parcel\"", "\"key\"");
    assert_ne!(older, kept);
    fs::write(&file, older).unwrap();
    assert_eq!(both.moves.read(THREAD), Ok(Some(record)));
}
