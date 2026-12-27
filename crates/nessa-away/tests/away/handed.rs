use crate::{
    chats::{signed_in, Both, TheirBox},
    folders::folder_runs,
    support::*,
};
use nessa_away::{
    application::{AwayRecords, ChatRecords},
    domain::{AwayError, ChatRecord, ChatRuns, HandedChat, HandedWish, SeatStands},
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

const WISHES: [HandedWish; 3] = [
    HandedWish::Nothing,
    HandedWish::Cancel,
    HandedWish::TakeBack,
];
const SEATS: [SeatStands; 3] = [SeatStands::Held, SeatStands::Open, SeatStands::Shut];

fn handed(wish: HandedWish, before: Option<(ChatPlace, String)>) -> ChatRuns {
    ChatRuns::HandedTo(HandedChat::restored("an-invitation".into(), wish, before).unwrap())
}

fn received(stands: SeatStands) -> ChatRuns {
    ChatRuns::Received {
        invitation: "an-invitation".into(),
        stands,
    }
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
        let is_open = runs == received(SeatStands::Open);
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
        let deletes = "sessionCopies.delete";
        let _ = there
            .asked(&signed_in("owner"), deletes, order(deletes))
            .await;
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
    let handed_while_away = HandedChat::restored("an-invitation".into(), WISHES[0], before);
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
    given.runs = handed(HandedWish::Nothing, Some((place, machine)));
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
