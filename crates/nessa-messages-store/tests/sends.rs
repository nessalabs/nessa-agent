use nessa_data::local::rusqlite::Connection;
use nessa_messages::{NotSent, Order, Orders, Outcome, Standing, Stood};
use nessa_messages_store::SentMessages;

fn order(text: &str) -> Order {
    Order {
        id: "card:1".to_owned(),
        chat: "chat".to_owned(),
        who: "me".to_owned(),
        to: "+16045550142".to_owned(),
        text: text.to_owned(),
    }
}

fn place(folder: &tempfile::TempDir) -> std::path::PathBuf {
    let private = folder.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    private.join("sent-messages.sqlite3")
}

#[tokio::test]
async fn spec_messages_019_one_request_is_sent_once_also_after_a_restart() {
    let folder = tempfile::tempdir().unwrap();
    let file = place(&folder);
    let late = order("Running late");
    let kept = SentMessages::open(&file).unwrap();
    let stood = |kept: SentMessages, words: &'static str| async move {
        kept.stood("card:1", words).await.unwrap()
    };
    assert_eq!(stood(kept.clone(), "Running late").await, Stood::NotOut);
    assert_eq!(kept.begin(&late, 1).await, Ok(Standing::Go));
    assert_eq!(stood(kept.clone(), "Running late").await, Stood::Going);
    drop(kept);
    let kept = SentMessages::open(&file).unwrap();
    assert_eq!(stood(kept.clone(), "Running late").await, Stood::Unknown);
    assert_eq!(kept.begin(&late, 2).await, Ok(Standing::Unknown));
    assert_eq!(kept.begin(&order("Hi"), 2).await, Ok(Standing::Unknown));

    let next = |who: &str, text| Order {
        id: "card:2".to_owned(),
        who: who.to_owned(),
        ..order(text)
    };
    assert_eq!(kept.begin(&next("me", "Hi"), 3).await, Ok(Standing::Go));
    kept.ended(&next("me", "Hi"), &Outcome::Sent, 4)
        .await
        .unwrap();
    for text in ["Hi", "Bye"] {
        let words = "Hi".to_owned();
        let standing = kept.begin(&next("you", text), 5).await;
        assert_eq!(standing, Ok(Standing::Sent { words }));
    }
    for (words, these_words) in [("Hi", true), ("Bye", false)] {
        let out = kept.stood("card:2", words).await;
        assert_eq!(out, Ok(Stood::Out { these_words }));
    }
}

#[tokio::test]
async fn spec_messages_019_what_was_surely_not_sent_can_be_sent_again() {
    let folder = tempfile::tempdir().unwrap();
    let kept = SentMessages::open(&place(&folder)).unwrap();
    let late = order("Running late");
    let refused = Outcome::NotSent(NotSent::NotAllowed);
    for (ended, next) in [
        (refused, Standing::Go),
        (Outcome::Unknown, Standing::Unknown),
    ] {
        kept.begin(&late, 1).await.unwrap();
        kept.ended(&late, &ended, 2).await.unwrap();
        assert_eq!(kept.begin(&late, 3).await, Ok(next));
        kept.ended(&late, &Outcome::NotSent(NotSent::NotAllowed), 4)
            .await
            .unwrap();
    }
}

#[tokio::test]
async fn spec_messages_019_an_end_that_could_not_be_written_is_unknown_at_once() {
    let folder = tempfile::tempdir().unwrap();
    let file = place(&folder);
    let kept = SentMessages::open(&file).unwrap();
    let late = order("Running late");
    kept.begin(&late, 1).await.unwrap();
    assert_eq!(kept.stood("card:1", "Hi").await, Ok(Stood::Going));
    assert!(kept.ended(&late, &Outcome::Sent, u64::MAX).await.is_err());
    assert_eq!(kept.stood("card:1", "Hi").await, Ok(Stood::Unknown));
    assert_eq!(kept.begin(&late, 2).await, Ok(Standing::Unknown));
}

#[tokio::test]
async fn spec_messages_019_an_end_that_another_writer_kept_out_is_unknown_at_once() {
    let folder = tempfile::tempdir().unwrap();
    let file = place(&folder);
    let kept = SentMessages::open(&file).unwrap();
    let late = order("Running late");
    kept.begin(&late, 1).await.unwrap();
    let other = Connection::open(&file).unwrap();
    other.execute_batch("BEGIN IMMEDIATE").unwrap();
    assert!(kept.ended(&late, &Outcome::Sent, 2).await.is_err());
    other.execute_batch("ROLLBACK").unwrap();
    assert_eq!(kept.stood("card:1", "Hi").await, Ok(Stood::Unknown));
}

#[tokio::test]
async fn spec_messages_019_the_texts_of_a_deleted_chat_are_forgotten() {
    let folder = tempfile::tempdir().unwrap();
    let kept = SentMessages::open(&place(&folder)).unwrap();
    let other = Order {
        id: "card:2".to_owned(),
        chat: "another".to_owned(),
        ..order("Hi")
    };
    for order in [&order("Hi"), &other] {
        kept.begin(order, 1).await.unwrap();
        kept.ended(order, &Outcome::Sent, 2).await.unwrap();
    }
    kept.forget("chat").await.unwrap();
    assert_eq!(kept.stood("card:1", "Hi").await, Ok(Stood::NotOut));
    let out = Ok(Stood::Out { these_words: true });
    assert_eq!(kept.stood("card:2", "Hi").await, out);
}
