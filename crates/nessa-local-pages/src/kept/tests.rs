use http::{HeaderMap, StatusCode};

use super::*;
use crate::PageAnswer;

fn parts(length: usize) -> Parts {
    let body = vec![7; length].into();
    PageAnswer::new(StatusCode::OK, HeaderMap::new(), body, false)
        .unwrap()
        .into_parts(&[], &[])
}

const THREE_PARTS: usize = 130 * 1024;

async fn kept(answers: &Answers, parts: &Parts) -> Uuid {
    let place = answers.place().await.expect("a place is free");
    answers.keep(parts, place).expect("there is a rest")
}

fn free(answers: &Answers) -> usize {
    answers.places.available_permits()
}

#[tokio::test(start_paused = true)]
async fn an_answer_is_kept_until_each_part_was_read_in_any_order() {
    let (answers, _open) = Answers::of_a_connection(RoomForAnswers::default());
    let parts = parts(THREE_PARTS);
    let id = kept(&answers, &parts).await;
    let starts: Vec<_> = parts.later().collect();
    let [second, third] = starts[..] else {
        panic!("three parts")
    };
    assert_eq!(answers.part(id, 1), Err(NoPart::NotAPart));
    assert_eq!(answers.part(id, third).unwrap(), parts.from(third).unwrap());
    assert_eq!(answers.part(id, third).unwrap(), parts.from(third).unwrap());
    assert_eq!(free(&answers), OF_ONE_CONNECTION - 1);
    answers.part(id, second).unwrap();
    assert_eq!(answers.part(id, second), Err(NoPart::Gone));
    assert_eq!(free(&answers), OF_ONE_CONNECTION);
}

#[tokio::test(start_paused = true)]
async fn an_answer_nobody_reads_goes_after_a_while_and_a_read_puts_that_off() {
    let (answers, _open) = Answers::of_a_connection(RoomForAnswers::default());
    let parts = parts(THREE_PARTS);
    let id = kept(&answers, &parts).await;
    let second = parts.later().next().unwrap();
    clock::sleep(KEPT_UNREAD - Duration::from_secs(1)).await;
    answers.part(id, second).unwrap();
    clock::sleep(KEPT_UNREAD - Duration::from_secs(1)).await;
    answers.part(id, second).unwrap();
    clock::sleep(KEPT_UNREAD + Duration::from_secs(1)).await;
    assert_eq!(free(&answers), OF_ONE_CONNECTION);
    assert_eq!(answers.part(id, second), Err(NoPart::Gone));
}

#[tokio::test(start_paused = true)]
async fn a_whole_answer_keeps_nothing() {
    let (answers, _open) = Answers::of_a_connection(RoomForAnswers::default());
    let place = answers.place().await.unwrap();
    assert_eq!(answers.keep(&parts(10), place), None);
    assert_eq!(free(&answers), OF_ONE_CONNECTION);
}

#[tokio::test(start_paused = true)]
async fn one_connection_has_eight_places_and_the_gateway_thirty_two() {
    let gateway = RoomForAnswers::default();
    let connections: Vec<_> = (0..5)
        .map(|_| Answers::of_a_connection(gateway.clone()))
        .collect();
    let mut taken = Vec::new();
    for (answers, _) in &connections[..4] {
        for _ in 0..OF_ONE_CONNECTION {
            taken.push(answers.place().await.unwrap());
        }
        assert!(answers.place().await.is_none());
    }
    assert_eq!(taken.len(), AT_ONCE);
    assert!(connections[4].0.place().await.is_none());
    assert_eq!(free(&connections[4].0), OF_ONE_CONNECTION);
    let waiting = connections[4].0.place();
    taken.pop();
    assert!(waiting.await.is_some());
}

#[tokio::test(start_paused = true)]
async fn what_a_connection_kept_goes_with_it() {
    let gateway = RoomForAnswers::default();
    let (answers, _open) = Answers::of_a_connection(gateway.clone());
    kept(&answers, &parts(THREE_PARTS)).await;
    assert_eq!(gateway.0.available_permits(), AT_ONCE - 1);
    drop(answers);
    assert_eq!(gateway.0.available_permits(), AT_ONCE);
}

#[tokio::test(start_paused = true)]
async fn a_fifth_that_would_wait_is_told_at_once() {
    let (answers, _open) = Answers::of_a_connection(RoomForAnswers::default());
    let mut taken = Vec::new();
    for _ in 0..OF_ONE_CONNECTION {
        taken.push(answers.place().await.unwrap());
    }
    let started = clock::now();
    let fifth = async {
        tokio::task::yield_now().await;
        assert!(answers.place().await.is_none());
        assert_eq!(clock::now(), started);
        taken.clear();
    };
    let four = [(); WAITING_OF_ONE_CONNECTION].map(|()| answers.place());
    let (four, ()) = tokio::join!(futures_util::future::join_all(four), fifth);
    assert!(four.iter().all(Option::is_some));
}

#[tokio::test(start_paused = true)]
async fn work_ends_with_the_connection() {
    let (answers, open) = Answers::of_a_connection(RoomForAnswers::default());
    assert_eq!(answers.while_open(async { 1 }).await, Some(1));
    let never = answers.while_open(std::future::pending::<()>());
    let (ended, ()) = tokio::join!(never, async { drop(open) });
    assert_eq!(ended, None);
}
