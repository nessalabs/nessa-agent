use super::{StartStderr, TAIL_BYTES};
use crate::infrastructure::clock::{Clock, RuntimeClock};
use std::time::Duration;
use tokio::io::AsyncWriteExt;

fn environment() -> Vec<(String, String)> {
    vec![
        ("HOME".to_owned(), "/home/someone".to_owned()),
        ("PROVIDER_KEY".to_owned(), "sk-secret-0123456789".to_owned()),
        ("SHORT".to_owned(), "1".to_owned()),
    ]
}

async fn tail(stderr: &mut StartStderr) -> String {
    let clock = RuntimeClock::new();
    stderr
        .tail_by(&clock, clock.now() + Duration::from_secs(5))
        .await
}

#[tokio::test]
async fn spec_hostrt_043_the_tail_names_environment_values_by_name() {
    let printed: &[u8] =
        b"sandbox-exec: nested sandbox refused at /home/someone/.kiro with sk-secret-0123456789 1\n";
    let mut stderr = StartStderr::read(printed, environment());
    assert_eq!(
        tail(&mut stderr).await,
        "sandbox-exec: nested sandbox refused at $HOME/.kiro with $PROVIDER_KEY 1\n"
    );
}

#[tokio::test]
async fn spec_hostrt_043_the_tail_is_the_last_of_what_was_printed() {
    let mut printed = vec![b'a'; 3 * TAIL_BYTES];
    printed.extend_from_slice(b"the last line\n");
    let mut stderr = StartStderr::read(std::io::Cursor::new(printed), Vec::new());
    let kept = tail(&mut stderr).await;
    assert_eq!(kept.len(), TAIL_BYTES);
    assert!(kept.ends_with("the last line\n"));
}

#[tokio::test]
async fn spec_hostrt_043_a_value_cut_at_the_front_is_not_shown_in_part() {
    let value = "sk-secret-0123456789";
    let mut printed = vec![b'f'; TAIL_BYTES];
    printed.extend_from_slice(value.as_bytes());
    printed.extend(vec![b'x'; TAIL_BYTES - value.len() / 2]);
    let mut stderr = StartStderr::read(std::io::Cursor::new(printed), environment());
    let kept = tail(&mut stderr).await;
    assert!(!kept.contains(&value[value.len() / 2..]), "{kept}");
    assert!(kept.len() <= TAIL_BYTES);
}

#[tokio::test]
async fn spec_hostrt_043_nothing_is_kept_once_the_start_answered() {
    let (mut agent, read) = tokio::io::duplex(64);
    let mut stderr = StartStderr::read(read, environment());
    agent.write_all(b"before\n").await.unwrap();
    tokio::task::yield_now().await;
    stderr.stop_keeping();
    agent
        .write_all(b"after sk-secret-0123456789\n")
        .await
        .unwrap();
    drop(agent);
    assert_eq!(tail(&mut stderr).await, "");
}

#[tokio::test]
async fn spec_hostrt_043_stderr_is_still_read_after_the_start() {
    let (mut agent, read) = tokio::io::duplex(64);
    let stderr = StartStderr::read(read, Vec::new());
    stderr.stop_keeping();
    let written = tokio::time::timeout(
        Duration::from_secs(5),
        agent.write_all(&vec![b'z'; 64 * 1024]),
    )
    .await;
    assert!(matches!(written, Ok(Ok(()))));
}

#[tokio::test]
async fn spec_hostrt_043_the_wait_ends_at_its_deadline_while_stderr_stays_open() {
    let (mut agent, read) = tokio::io::duplex(64);
    let mut stderr = StartStderr::read(read, Vec::new());
    agent.write_all(b"still running\n").await.unwrap();
    tokio::task::yield_now().await;
    let clock = RuntimeClock::new();
    let kept = stderr
        .tail_by(&clock, clock.now() + Duration::from_millis(50))
        .await;
    assert_eq!(kept, "still running\n");
    drop(agent);
}

#[tokio::test]
async fn spec_hostrt_043_a_value_still_being_written_is_not_shown_in_part() {
    let (mut agent, read) = tokio::io::duplex(64);
    let mut stderr = StartStderr::read(read, environment());
    agent.write_all(b"invalid key sk-secret-01").await.unwrap();
    tokio::task::yield_now().await;
    let clock = RuntimeClock::new();
    let kept = stderr
        .tail_by(&clock, clock.now() + Duration::from_millis(50))
        .await;
    assert_eq!(kept, "invalid key ");
    drop(agent);
}

#[tokio::test]
async fn spec_hostrt_043_a_cut_tail_is_bounded_and_holds_no_value() {
    let name = "A_NAME_MUCH_LONGER_THAN_ITS_VALUE".to_owned();
    let value = "12345678".to_owned();
    let mut printed = Vec::new();
    for _ in 0..600 {
        printed.extend_from_slice(b"line 12345678\n");
    }
    let mut stderr = StartStderr::read(std::io::Cursor::new(printed), vec![(name, value)]);
    let kept = tail(&mut stderr).await;
    assert!(kept.len() <= TAIL_BYTES, "{}", kept.len());
    assert!(kept.ends_with("line $A_NAME_MUCH_LONGER_THAN_ITS_VALUE\n"));
    assert!(!kept.contains("12345678"));
}

#[tokio::test]
async fn spec_hostrt_043_a_cut_tail_of_other_scripts_is_kept_whole() {
    for front in ["é", "日本", "\u{1F600}"] {
        for skip in 0..4 {
            let mut printed = front.repeat(TAIL_BYTES).into_bytes();
            printed.drain(..skip);
            printed.extend_from_slice("no newline here, ünïcödé".as_bytes());
            let mut stderr = StartStderr::read(std::io::Cursor::new(printed), environment());
            let kept = tail(&mut stderr).await;
            assert!(kept.len() <= TAIL_BYTES);
            assert!(kept.ends_with("no newline here, ünïcödé"), "{front} {skip}");
        }
    }
}

#[tokio::test]
async fn spec_hostrt_043_a_cut_value_holding_another_is_not_shown_in_part() {
    let outer = "zBBBBBBBBsecret".to_owned();
    let environment = vec![
        ("OUTER".to_owned(), outer.clone()),
        ("A_NAME_OF_TWENTY_FOUR_CH".to_owned(), "BBBBBBBB".to_owned()),
    ];
    let mut printed = vec![b'f'; TAIL_BYTES];
    printed.extend_from_slice(outer.as_bytes());
    printed.extend(vec![b'x'; TAIL_BYTES + 1]);
    let mut stderr = StartStderr::read(std::io::Cursor::new(printed), environment);
    let kept = tail(&mut stderr).await;
    assert!(!kept.contains("secret"), "{kept}");
    assert!(kept.len() <= TAIL_BYTES);
}

async fn shown_for(printed: &[u8], environment: Vec<(String, String)>) -> String {
    let (mut agent, read) = tokio::io::duplex(4096);
    let mut stderr = StartStderr::read(read, environment);
    agent.write_all(printed).await.unwrap();
    tokio::task::yield_now().await;
    let clock = RuntimeClock::new();
    let kept = stderr
        .tail_by(&clock, clock.now() + Duration::from_millis(50))
        .await;
    drop(agent);
    kept
}

#[tokio::test]
async fn spec_hostrt_043_an_unfinished_value_holding_another_is_not_shown_in_part() {
    let kept = shown_for(
        b"error: pre_WWWWWWWW_po",
        vec![
            ("OUTER".to_owned(), "pre_WWWWWWWW_post".to_owned()),
            ("INNER".to_owned(), "WWWWWWWW".to_owned()),
        ],
    )
    .await;
    assert_eq!(kept, "error: ");
}

#[tokio::test]
async fn spec_hostrt_043_an_unfinished_value_cut_inside_a_character_is_not_shown_in_part() {
    let value = "secretvalé".to_owned();
    let mut printed = b"error: ".to_vec();
    printed.extend_from_slice(&value.as_bytes()[..value.len() - 1]);
    let kept = shown_for(&printed, vec![("KEY".to_owned(), value)]).await;
    assert_eq!(kept, "error: ");
}

#[tokio::test]
async fn spec_hostrt_043_values_that_overlap_are_both_hidden() {
    let kept = shown_for(
        b"got xxxxAAAAyyyy.",
        vec![
            ("FIRST".to_owned(), "xxxxAAAA".to_owned()),
            ("SECOND".to_owned(), "AAAAyyyy".to_owned()),
        ],
    )
    .await;
    assert_eq!(kept, "got $FIRST$SECOND.");
}
