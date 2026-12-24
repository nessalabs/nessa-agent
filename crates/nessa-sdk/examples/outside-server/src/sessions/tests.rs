use super::*;
use nessa_sdk::session_storage::InMemoryStorage;

fn sessions() -> Sessions {
    sessions_in(Arc::new(InMemoryStorage::default()))
}

fn sessions_in(records: Arc<dyn SessionStorage>) -> Sessions {
    Sessions::new("/bin/sh".into(), ".".into(), records)
}

async fn opened(sessions: &Sessions) -> Arc<InUse> {
    let opened = sessions.open("one").await;
    opened.unwrap_or_else(|_| panic!("the session did not open"))
}

#[tokio::test]
async fn a_late_report_leaves_the_agent_that_took_over() {
    let sessions = sessions();
    let first = Arc::downgrade(&opened(&sessions).await);
    sessions.let_go_of("one", &first).await;
    assert!(sessions.running("one").await.is_none());
    let second = Arc::downgrade(&opened(&sessions).await);
    sessions.let_go_of("one", &first).await;
    let running = sessions.running("one").await.expect("the second agent");
    assert_eq!(Arc::as_ptr(&running), second.as_ptr());
}

#[tokio::test]
async fn an_ended_session_opens_again_once_nobody_uses_the_old_agent() {
    let sessions = Arc::new(sessions());
    let old = opened(&sessions).await;
    let ending = tokio::spawn({
        let sessions = sessions.clone();
        async move { sessions.end("one").await }
    });
    while sessions.agents.try_lock().is_ok() && !ending.is_finished() {
        tokio::task::yield_now().await;
    }
    assert!(!ending.is_finished());
    let next = tokio::spawn({
        let sessions = sessions.clone();
        async move { sessions.open("one").await.is_ok() }
    });
    for _ in 0..100 {
        tokio::task::yield_now().await;
    }
    assert!(!ending.is_finished() && !next.is_finished());
    drop(old);
    assert_eq!(ending.await.unwrap(), Ok(()));
    assert!(next.await.unwrap());
}

#[tokio::test]
async fn a_server_that_stops_opens_nothing_and_cannot_say_what_ran() {
    let sessions = sessions();
    drop(opened(&sessions).await);
    assert!(sessions.stop().await.is_empty());
    let Err(refusal) = sessions.send("one", NewTurn::new("hello")).await else {
        panic!("a stopped server sent a message");
    };
    assert!(matches!(refusal, Refusal::Stopping) && refusal.may_have_happened());
    assert!(sessions.end("one").await.is_err());
}

#[tokio::test]
async fn a_session_that_is_open_somewhere_else_cannot_say_what_ran() {
    let records = Arc::new(InMemoryStorage::default());
    let elsewhere = sessions_in(records.clone());
    let _open = opened(&elsewhere).await;
    let sent = sessions_in(records)
        .send("one", NewTurn::new("hello"))
        .await;
    let Err(refusal) = sent else {
        panic!("two agents took one session");
    };
    assert!(matches!(refusal, Refusal::Open(_)) && refusal.may_have_happened());
}
