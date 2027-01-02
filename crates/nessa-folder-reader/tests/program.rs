use nessa_folder_reader::answers_once;
use std::process::Command;
use std::time::{Duration, Instant};

const HANGS: &str = "NESSA_TEST_HANGS";

#[test]
fn spec_apitest_003_ends_by_itself() {
    it_ends_by_itself("spec_apitest_003_ends_by_itself");
}

#[test]
fn spec_foundserver_004_ends_by_itself() {
    it_ends_by_itself("spec_foundserver_004_ends_by_itself");
}

fn it_ends_by_itself(test: &str) {
    if std::env::var_os(HANGS).is_some() {
        let _ = answers_once(
            HANGS,
            Duration::from_millis(200),
            |asked: Option<String>| {
                std::thread::sleep(Duration::from_secs(60));
                asked
            },
        );
        return;
    }
    let started = Instant::now();
    let ended = Command::new(std::env::current_exe().unwrap())
        .args([test, "--exact"])
        .env(HANGS, "\"hello\"")
        .output()
        .unwrap();
    assert_eq!(ended.status.code(), Some(1));
    assert!(started.elapsed() < Duration::from_secs(30));
}
