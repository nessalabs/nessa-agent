use crate::{
    chats::{signed_in, Both},
    support::{THEIRS, THREAD},
};
use async_trait::async_trait;
use nessa_away::{
    application::{Fetched, FolderCall, FolderCalls, FolderRunSettings, FolderRuns, FoldersHere},
    domain::AwayError,
    presentation::ChatPlacesArea,
};
use nessa_contract_machines::methods::SessionPlacesList;
use nessa_conversation::{
    application::{FarFolders, FolderAsk, FolderRequest, NOT_AWAY},
    domain::ChannelId,
};
use nessa_conversation_core::ConversationId;
use nessa_gateway_frame::testing::ask;
use serde_json::json;
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{sync::watch, task::JoinHandle};

#[derive(Default)]
pub struct MacFolders {
    used: Mutex<Vec<(String, String, String)>>,
    asks: Mutex<Option<FolderAsk>>,
    takes: Mutex<Duration>,
    at_work: Arc<()>,
}

#[async_trait]
impl FoldersHere for MacFolders {
    fn asks(&self, _: &str) -> Option<FolderAsk> {
        self.asks.lock().unwrap().clone()
    }

    async fn use_folder(
        &self,
        call: &FolderCall,
        machine: &str,
        who: &str,
    ) -> Result<String, String> {
        let used = (call.chat.clone(), machine.to_owned(), who.to_owned());
        self.used.lock().unwrap().push(used);
        let _at_work = self.at_work.clone();
        let takes = *self.takes.lock().unwrap();
        tokio::time::sleep(takes).await;
        match &call.request {
            FolderRequest::Write { .. } => Err("folder_not_linked".into()),
            request => Ok(format!("read {}", request.path())),
        }
    }
}

pub fn folder_runs(both: &Both, folders: Arc<MacFolders>) -> Arc<FolderRuns> {
    Arc::new(FolderRuns::new(
        both.world.aways.clone(),
        both.records.clone(),
        folders,
        FolderRunSettings {
            look_every: Duration::from_secs(5),
            first_wait: Duration::from_secs(1),
            quiet_after: Duration::from_secs(90),
            too_old_for: Duration::from_secs(600),
        },
    ))
}

fn read() -> FolderRequest {
    FolderRequest::Read {
        path: "/notes/a".into(),
        offset: 0,
    }
}

fn asks_for(
    calls: &Arc<FolderCalls>,
    request: FolderRequest,
) -> (JoinHandle<Result<String, String>>, watch::Sender<bool>) {
    let (stop, stopped) = watch::channel(false);
    let calls = calls.clone();
    let asked = tokio::spawn(async move {
        let chat = ConversationId::new(THREAD).unwrap();
        calls.ask(chat, request, stopped).await
    });
    (asked, stop)
}

async fn away() -> (Both, Arc<FolderCalls>, Arc<MacFolders>, Arc<FolderRuns>) {
    let both = Both::new().await;
    both.goes().await;
    let folders = Arc::new(MacFolders::default());
    let runs = folder_runs(&both, folders.clone());
    let calls = both.there.folders.calls.clone();
    tokio::time::pause();
    (both, calls, folders, runs)
}

fn starts_with(answer: &Result<String, String>, code: &str) -> bool {
    matches!(answer, Err(why) if why.starts_with(code))
}

#[tokio::test]
async fn spec_folderlink_001_the_computer_fetches_and_answers_what_a_chat_asks() {
    let (both, calls, folders, runs) = away().await;
    let serving = tokio::spawn(runs.clone().keep_serving());
    runs.notice();
    let (asked, _stop) = asks_for(&calls, read());
    assert_eq!(asked.await.unwrap(), Ok("read /notes/a".into()));
    let write = FolderRequest::Write {
        path: "/notes/a".into(),
        content: "new".into(),
        version: None,
    };
    let (asked, _stop) = asks_for(&calls, write);
    assert_eq!(asked.await.unwrap(), Err("folder_not_linked".into()));
    let by = (THREAD.to_owned(), THEIRS.to_owned(), "owner".to_owned());
    assert_eq!(*folders.used.lock().unwrap(), [by.clone(), by]);
    serving.abort();
    drop(both);
}

#[tokio::test]
async fn a_chat_that_is_not_away_is_sent_to_its_own_files() {
    let (both, calls, _, _) = away().await;
    tokio::time::resume();
    both.comes_back().await;
    let (asked, _stop) = asks_for(&calls, read());
    assert_eq!(asked.await.unwrap(), Err(NOT_AWAY.into()));
    let at_home = Arc::new(FolderCalls::new(both.records.clone()));
    let (asked, _stop) = asks_for(&at_home, read());
    assert_eq!(asked.await.unwrap(), Err(NOT_AWAY.into()));
}

#[tokio::test]
async fn a_call_nobody_fetches_was_not_done_and_one_that_was_may_be() {
    let (_both, calls, _, _) = away().await;
    let chats = [THREAD.to_owned()];
    let (asked, _stop) = asks_for(&calls, read());
    assert!(starts_with(&asked.await.unwrap(), "computer_unreachable"));
    let none = calls.take(&chats, &[], Duration::from_secs(1)).await;
    assert_eq!(none, Fetched::default());

    let (asked, _stop) = asks_for(&calls, read());
    let long = Duration::from_secs(50);
    let taken = calls.take(&chats, &[], long).await.call.unwrap();
    let working = [taken.id.clone()];
    for _ in 0..4 {
        let none = calls.take(&chats, &working, long).await;
        assert_eq!(none, Fetched::default());
        assert!(!asked.is_finished());
    }
    assert!(starts_with(&asked.await.unwrap(), "outcome_unknown"));
    let ended = calls.take(&chats, &working, long).await.ended;
    assert_eq!(ended, working);
    calls.answer(&taken.id, Ok("late".into()));
}

#[tokio::test]
async fn a_stopped_turn_takes_its_call_back() {
    let (_both, calls, _, _) = away().await;
    let (asked, stop) = asks_for(&calls, read());
    tokio::time::sleep(Duration::from_secs(1)).await;
    stop.send(true).unwrap();
    assert_eq!(asked.await.unwrap(), Err("stopped".into()));
    let chats = [THREAD.to_owned()];
    let none = calls.take(&chats, &[], Duration::from_secs(1)).await;
    assert_eq!(none, Fetched::default());
}

#[tokio::test]
async fn a_change_stopped_after_it_was_fetched_may_have_been_made() {
    let (_both, calls, _, _) = away().await;
    let write = || FolderRequest::Write {
        path: "/notes/a".into(),
        content: "new".into(),
        version: None,
    };
    let chats = [THREAD.to_owned()];
    for (request, taken, code) in [
        (write(), false, "stopped"),
        (write(), true, "outcome_unknown"),
        (read(), true, "stopped"),
    ] {
        let (asked, stop) = asks_for(&calls, request);
        tokio::time::sleep(Duration::from_secs(1)).await;
        if taken {
            let fetched = calls.take(&chats, &[], Duration::ZERO).await;
            assert!(fetched.call.is_some());
        }
        stop.send(true).unwrap();
        assert!(starts_with(&asked.await.unwrap(), code));
    }
}

#[tokio::test]
async fn a_change_answered_as_the_turn_stops_is_told_as_it_ended() {
    let (_both, calls, _, _) = away().await;
    let chats = [THREAD.to_owned()];
    for _ in 0..32 {
        let write = FolderRequest::Write {
            path: "/notes/a".into(),
            content: "new".into(),
            version: None,
        };
        let (asked, stop) = asks_for(&calls, write);
        tokio::time::sleep(Duration::from_millis(1)).await;
        let fetched = calls.take(&chats, &[], Duration::ZERO).await;
        calls.answer(&fetched.call.unwrap().id, Ok("written".into()));
        stop.send(true).unwrap();
        assert_eq!(asked.await.unwrap(), Ok("written".into()));
    }
}

#[tokio::test]
async fn a_call_is_done_once_when_the_way_breaks() {
    let (both, calls, folders, runs) = away().await;
    let serving = tokio::spawn(runs.clone().keep_serving());
    let far = &both.world.cloud.far;
    far.answers_lost.lock().unwrap().push("folderCalls.answer");
    runs.notice();
    let (asked, _stop) = asks_for(&calls, read());
    assert_eq!(asked.await.unwrap(), Ok("read /notes/a".into()));
    far.loses.lock().unwrap().push("folderCalls.answer");
    let (asked, _stop) = asks_for(&calls, read());
    assert_eq!(asked.await.unwrap(), Ok("read /notes/a".into()));
    assert_eq!(folders.used.lock().unwrap().len(), 2);

    runs.notice();
    tokio::time::sleep(Duration::from_secs(30)).await;
    far.answers_lost.lock().unwrap().push("folderCalls.take");
    let (asked, _stop) = asks_for(&calls, read());
    assert!(starts_with(&asked.await.unwrap(), "outcome_unknown"));
    assert_eq!(folders.used.lock().unwrap().len(), 2);
    serving.abort();
}

#[tokio::test]
async fn a_long_answer_keeps_its_call_and_holds_up_no_other() {
    let (both, calls, folders, runs) = away().await;
    *folders.takes.lock().unwrap() = Duration::from_secs(400);
    let serving = tokio::spawn(runs.clone().keep_serving());
    runs.notice();
    let (slow, _stop) = asks_for(&calls, read());
    tokio::time::sleep(Duration::from_secs(20)).await;
    *folders.takes.lock().unwrap() = Duration::ZERO;
    let (quick, _stop) = asks_for(&calls, read());
    assert_eq!(quick.await.unwrap(), Ok("read /notes/a".into()));
    assert!(!slow.is_finished());
    assert_eq!(slow.await.unwrap(), Ok("read /notes/a".into()));
    serving.abort();
    drop(both);
}

#[tokio::test]
async fn a_chat_that_just_arrived_is_served_at_the_next_look_of_a_window() {
    let both = Both::new().await;
    let runs = folder_runs(&both, Arc::new(MacFolders::default()));
    let calls = both.there.folders.calls.clone();
    let serving = tokio::spawn(runs.clone().keep_serving());
    runs.notice();
    tokio::task::yield_now().await;
    both.goes().await;
    tokio::time::pause();
    let began = tokio::time::Instant::now();
    runs.notice();
    let (asked, _stop) = asks_for(&calls, read());
    assert_eq!(asked.await.unwrap(), Ok("read /notes/a".into()));
    assert!(tokio::time::Instant::now() - began < Duration::from_secs(2));
    serving.abort();
}

#[tokio::test]
async fn a_quiet_machine_is_left_to_sleep() {
    let (both, _, _, runs) = away().await;
    let takes = || both.world.cloud.far.asked("folderCalls.take").len();
    let serving = tokio::spawn(runs.clone().keep_serving());
    tokio::time::sleep(Duration::from_secs(300)).await;
    assert_eq!(takes(), 0);
    runs.notice();
    tokio::time::sleep(Duration::from_secs(300)).await;
    let asked = takes();
    assert!((3..=6).contains(&asked), "{asked}");
    tokio::time::sleep(Duration::from_secs(300)).await;
    assert_eq!(takes(), asked);

    *both.there.side.at_work.lock().unwrap() = true;
    runs.notice();
    tokio::time::sleep(Duration::from_secs(300)).await;
    assert!(takes() >= asked + 10);
    serving.abort();
}

#[tokio::test]
async fn an_older_nessa_there_is_not_asked_over_and_over() {
    let (both, calls, _, runs) = away().await;
    let refused = AwayError::Refused("not_supported".into());
    let far = &both.world.cloud.far;
    far.refuses
        .lock()
        .unwrap()
        .insert("folderCalls.take", refused);
    let serving = tokio::spawn(runs.clone().keep_serving());
    runs.notice();
    tokio::time::sleep(Duration::from_secs(60)).await;
    runs.notice();
    let (asked, _stop) = asks_for(&calls, read());
    assert!(starts_with(&asked.await.unwrap(), "computer_unreachable"));
    assert!(far.asked("folderCalls.take").is_empty());
    serving.abort();
}

#[tokio::test]
async fn a_passing_refusal_is_asked_again_soon() {
    let (both, calls, _, runs) = away().await;
    let refused = AwayError::Refused("unavailable".into());
    let far = &both.world.cloud.far;
    far.refuses
        .lock()
        .unwrap()
        .insert("folderCalls.take", refused);
    let serving = tokio::spawn(runs.clone().keep_serving());
    runs.notice();
    let (asked, _stop) = asks_for(&calls, read());
    assert_eq!(asked.await.unwrap(), Ok("read /notes/a".into()));
    serving.abort();
}

#[tokio::test]
async fn a_question_ends_when_its_chat_comes_home() {
    let (both, calls, folders, runs) = away().await;
    *folders.takes.lock().unwrap() = Duration::from_secs(600);
    let serving = tokio::spawn(runs.clone().keep_serving());
    runs.notice();
    let ask = FolderRequest::Ask {
        path: "/notes".into(),
        why: "to read them".into(),
    };
    let (asked, stop) = asks_for(&calls, ask);
    tokio::time::sleep(Duration::from_secs(5)).await;
    let waiting = || Arc::strong_count(&folders.at_work) > 1;
    assert!(waiting());
    stop.send(true).unwrap();
    asked.await.unwrap().unwrap_err();
    tokio::time::resume();
    both.comes_back().await;
    tokio::time::pause();
    tokio::time::sleep(Duration::from_secs(30)).await;
    assert!(!waiting());
    serving.abort();
}

#[tokio::test]
async fn a_question_ends_when_the_turn_that_asked_is_stopped() {
    let (both, calls, folders, runs) = away().await;
    *folders.takes.lock().unwrap() = Duration::from_secs(600);
    let serving = tokio::spawn(runs.clone().keep_serving());
    runs.notice();
    let ask = FolderRequest::Ask {
        path: "/notes".into(),
        why: "to read them".into(),
    };
    let (asked, stop) = asks_for(&calls, ask);
    tokio::time::sleep(Duration::from_secs(5)).await;
    let waiting = || Arc::strong_count(&folders.at_work) > 1;
    assert!(waiting());
    stop.send(true).unwrap();
    asked.await.unwrap().unwrap_err();
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert!(!waiting());
    let answers = both.world.cloud.far.asked("folderCalls.answer");
    assert!(answers.is_empty());
    serving.abort();
}

#[tokio::test]
async fn slow_calls_are_kept_when_no_more_can_be_taken_on() {
    let (both, calls, folders, runs) = away().await;
    *folders.takes.lock().unwrap() = Duration::from_secs(200);
    let serving = tokio::spawn(runs.clone().keep_serving());
    runs.notice();
    let mut slow: Vec<_> = (0..64).map(|_| asks_for(&calls, read())).collect();
    tokio::time::sleep(Duration::from_secs(100)).await;
    assert_eq!(folders.used.lock().unwrap().len(), 64);
    let ask = both.world.cloud.far.asked("folderCalls.take").len();
    assert!(ask < 64 + 20, "{ask}");
    let (stopped, stop) = slow.pop().unwrap();
    stop.send(true).unwrap();
    stopped.await.unwrap().unwrap_err();
    let (next, _stop) = asks_for(&calls, read());
    tokio::time::sleep(Duration::from_secs(30)).await;
    assert!(!next.is_finished());
    assert_eq!(folders.used.lock().unwrap().len(), 64);
    for (slow, _stop) in slow {
        assert_eq!(slow.await.unwrap(), Ok("read /notes/a".into()));
    }
    serving.abort();
    drop(both);
}

#[tokio::test]
async fn only_the_person_who_sent_a_chat_fetches_and_answers_for_it() {
    let (both, calls, _, _) = away().await;
    let (asked, _stop) = asks_for(&calls, read());
    tokio::time::sleep(Duration::from_secs(1)).await;
    let other = signed_in("somebody-else");
    let take =
        json!({ "requestId": "t", "sessionIds": [THREAD], "workingCallIds": [], "waitSeconds": 0 });
    let owner = signed_in("owner");
    let taken = both.there.asked(&other, "folderCalls.take", take.clone());
    assert_eq!(taken.await.unwrap()["call"], json!(null));
    let taken = both.there.asked(&owner, "folderCalls.take", take);
    let id = taken.await.unwrap()["call"]["callId"].clone();
    let said = json!({ "requestId": "a", "callId": id, "done": true, "said": "mine" });
    let answered = both.there.asked(&other, "folderCalls.answer", said.clone());
    assert_eq!(answered.await.unwrap_err().1, "not_allowed");
    let answered = both.there.asked(&owner, "folderCalls.answer", said);
    assert_eq!(answered.await, Ok(json!({})));
    assert_eq!(asked.await.unwrap(), Ok("mine".into()));
}

#[tokio::test]
async fn nobody_fetches_or_answers_for_a_chat_with_no_record_there() {
    let (both, calls, _, _) = away().await;
    let owner = signed_in("owner");
    let (_asked, _stop) = asks_for(&calls, read());
    tokio::time::sleep(Duration::from_secs(1)).await;
    let chats = [THREAD.to_owned()];
    let taken = calls.take(&chats, &[], Duration::ZERO).await.call.unwrap();
    let (_waits, _stays) = asks_for(&calls, read());
    tokio::time::sleep(Duration::from_secs(1)).await;
    both.there.loses_its_record();
    let said = json!({ "requestId": "a", "callId": taken.id, "done": true, "said": "x" });
    let answered = both.there.asked(&owner, "folderCalls.answer", said);
    assert_eq!(answered.await.unwrap_err().1, "not_allowed");
    *both.there.side.at_work.lock().unwrap() = true;
    let take = json!({
        "requestId": "t", "sessionIds": [THREAD], "workingCallIds": [], "waitSeconds": 0
    });
    let taken = both.there.asked(&owner, "folderCalls.take", take);
    let nothing = json!({ "call": null, "endedCallIds": [], "atWork": false });
    assert_eq!(taken.await, Ok(nothing));
}

#[tokio::test]
async fn many_chats_on_one_box_are_all_heard_in_one_sweep() {
    let (both, calls, _, runs) = away().await;
    both.sends_more(1_100);
    *both.there.side.at_work.lock().unwrap() = true;
    let serving = tokio::spawn(runs.clone().keep_serving());
    runs.notice();
    for _ in 0..4 {
        tokio::time::sleep(Duration::from_secs(47)).await;
        let began = tokio::time::Instant::now();
        let (asked, _stop) = asks_for(&calls, read());
        assert_eq!(asked.await.unwrap(), Ok("read /notes/a".into()));
        assert!(tokio::time::Instant::now() - began < Duration::from_secs(30));
    }
    serving.abort();
}

#[tokio::test]
async fn places_that_do_not_fit_one_answer_are_cut_and_it_says_so() {
    let (both, _, folders, runs) = away().await;
    both.sends_more(400);
    *folders.asks.lock().unwrap() = Some(FolderAsk {
        id: "one".into(),
        conversation: THREAD.into(),
        project: ChannelId::new("ch_abcdefghij").unwrap(),
        path: format!("/{}", "x".repeat(200)),
        why: "why".into(),
    });
    let area = ChatPlacesArea {
        moves: both.moves.clone(),
        folders: runs,
    };
    let listed = ask::<SessionPlacesList>(&area, &signed_in("owner"), json!({})).await;
    let listed = listed.unwrap();
    assert_eq!(listed["complete"], json!(false));
    assert!(listed["items"].as_array().unwrap().len() > 50);
    assert!(listed.to_string().len() < 65_536 - 1024);
}

#[tokio::test]
async fn the_question_a_chat_waits_on_is_shown_with_its_place() {
    let (both, _, folders, runs) = away().await;
    *folders.asks.lock().unwrap() = Some(FolderAsk {
        id: "one".into(),
        conversation: THREAD.into(),
        project: ChannelId::new("ch_abcdefghij").unwrap(),
        path: "/notes".into(),
        why: "to read them".into(),
    });
    let area = ChatPlacesArea {
        moves: both.moves.clone(),
        folders: runs,
    };
    let listed = ask::<SessionPlacesList>(&area, &signed_in("owner"), json!({})).await;
    let shown = json!({ "askId": "one", "path": "/notes", "why": "to read them" });
    assert_eq!(listed.unwrap()["items"][0]["folderAsk"], shown);
}
