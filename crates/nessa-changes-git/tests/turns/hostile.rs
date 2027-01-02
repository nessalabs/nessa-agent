use super::*;
use nessa_changes::application::{TurnEnd, TurnStart};
use nessa_changes::domain::OwnFiles;
use std::os::unix::fs::PermissionsExt;

async fn one_turn(chats: &Chats, change: impl FnOnce(&Path)) -> Arc<ReadyChange> {
    let turn = name("chat", "one");
    chats.starts(&turn, true).await;
    change(chats.path());
    chats.ends(&turn, &[]);
    chats.ready(&turn).await
}

fn paths(ready: &ReadyChange) -> Vec<&str> {
    let files = ready.listing.files().iter();
    files.map(|file| file.path.as_str()).collect()
}

fn is_whole(ready: &ReadyChange) -> bool {
    ready.turn.as_ref().unwrap().is_whole
}

#[tokio::test]
async fn spec_turnkeep_003_the_repositorys_programs_do_not_run() {
    let chats = repository();
    let ran = chats.path().join(".git/ran");
    for hook in ["reference-transaction", "post-index-change"] {
        let script = format!("#!/bin/sh\necho ran >> '{}'\nexit 1\n", ran.display());
        write(
            chats.path(),
            &format!(".git/hooks/{hook}"),
            script.as_bytes(),
        );
        let hook = chats.path().join(".git/hooks").join(hook);
        std::fs::set_permissions(hook, PermissionsExt::from_mode(0o755)).unwrap();
    }
    let config = chats.path().join(".git/config");
    let mut settings = std::fs::read_to_string(&config).unwrap();
    settings += &format!(
        "[filter \"a=b\"]\n\tclean = \"touch '{}'; cat\"\n",
        ran.display()
    );
    settings += "[core]\n\tignoreStat = true\n";
    std::fs::write(config, settings).unwrap();
    write(chats.path(), ".git/info/attributes", b"a.txt filter=a=b\n");
    let ready = one_turn(&chats, |root| write(root, "a.txt", b"changed\n")).await;
    assert_eq!(paths(&ready), ["a.txt"]);
    assert!(is_whole(&ready));
    assert!(!ran.exists());
    chats.turns.forget(chats.path(), "chat").await.unwrap();
    assert!(!ran.exists());
}

#[tokio::test]
async fn spec_turnkeep_003_line_endings_are_told_whatever_the_repository_says() {
    let chats = repository();
    write(chats.path(), ".git/info/attributes", b"* text=auto\n");
    write(chats.path(), "w.txt", b"x\r\ny\r\n");
    let ready = one_turn(&chats, |root| write(root, "w.txt", b"x\ny\n")).await;
    assert_eq!(paths(&ready), ["w.txt"]);
    assert_eq!(
        chats.side(&ready, "w.txt", FileSide::Old).await,
        b"x\r\ny\r\n"
    );
}

#[tokio::test]
async fn spec_turnkeep_003_a_file_that_is_still_there_is_never_told_as_gone() {
    let chats = repository();
    write(chats.path(), "notes.md", b"mine\n");
    let ready = one_turn(&chats, |root| {
        write(root, ".gitignore", b"*.log\nnotes.md\n")
    })
    .await;
    assert_eq!(paths(&ready), [".gitignore"]);
    assert!(!is_whole(&ready));

    let Opened::Repository(root) = chats.reader.open(chats.path()).await.unwrap() else {
        panic!("a repository")
    };
    let turn = name("chat", "two");
    let (execution, started) = ("run".to_owned(), 1);
    let look = chats.reader.look(&root, started).await.unwrap();
    let start = TurnStart {
        execution: execution.clone(),
        started,
    };
    chats
        .reader
        .keep_start(&root, &turn, start, &look)
        .await
        .unwrap();
    let ended = started + INDEX_AGE_MS;
    let look = chats.reader.look(&root, ended).await.unwrap();
    let end = TurnEnd {
        execution,
        own: OwnFiles::All,
        ended,
    };
    chats
        .reader
        .keep_end(&root, &turn, end, &look)
        .await
        .unwrap();
    let ready = chats.ready(&turn).await;
    assert!(
        paths(&ready).is_empty(),
        "an index made again tells the same"
    );
    assert!(is_whole(&ready));
}

#[tokio::test]
async fn spec_turnkeep_003_a_repository_inside_that_stops_being_one_is_not_new() {
    let chats = repository();
    write(chats.path(), "vendor/v.c", b"mine\n");
    git(&chats.path().join("vendor"), &["init", "-q"]);
    let stops = |root: &Path| std::fs::remove_dir_all(root.join("vendor/.git")).unwrap();
    let ready = one_turn(&chats, stops).await;
    assert!(paths(&ready).is_empty());
    assert!(!is_whole(&ready));
}

#[tokio::test]
async fn spec_turnkeep_001_a_new_file_beside_ignored_ones_is_told() {
    let chats = repository();
    write(chats.path(), "logs/a.log", b"ignored\n");
    let ready = one_turn(&chats, |root| write(root, "logs/new.txt", b"new\n")).await;
    assert_eq!(paths(&ready), ["logs/new.txt"]);
    assert!(is_whole(&ready));
}

#[tokio::test]
async fn spec_turnkeep_004_a_folder_reported_as_gone_covers_its_files() {
    let chats = repository();
    write(chats.path(), "d/x", b"x\n");
    let turn = name("chat", "one");
    chats.starts(&turn, false).await;
    std::fs::remove_dir_all(chats.path().join("d")).unwrap();
    chats.ends(&turn, &["d"]);
    assert_eq!(chats.files(&turn).await, ["d/x"]);
}

#[tokio::test]
async fn spec_turnkeep_004_a_turn_that_never_ended_may_still_have_been_there() {
    let chats = repository();
    let (theirs, mine) = (name("theirs", "one"), name("mine", "one"));
    chats.starts(&theirs, true).await;
    std::thread::sleep(std::time::Duration::from_millis(5));
    chats.starts(&mine, true).await;
    write(chats.path(), "a.txt", b"mine\n");
    write(chats.path(), "b.txt", b"theirs\n");
    let chats = chats_in(chats.dir);
    chats.starts(&mine, true).await;
    chats.ends(&mine, &["a.txt"]);
    assert_eq!(chats.files(&mine).await, ["a.txt"]);
}

#[tokio::test]
async fn spec_turnkeep_002_a_turn_whose_going_on_was_not_written_is_not_kept() {
    let chats = repository();
    let turn = name("chat", "one");
    chats.starts(&turn, true).await;
    write(chats.path(), "a.txt", b"first\n");
    chats.ends(&turn, &[]);
    assert_eq!(chats.files(&turn).await, ["a.txt"]);
    let lock = chats.path().join(".git/refs/nessa/turns/chat/one.lock");
    std::fs::write(&lock, "").unwrap();
    chats.starts(&turn, true).await;
    std::fs::remove_file(lock).unwrap();
    write(chats.path(), "b.txt", b"second\n");
    chats.ends(&turn, &[]);
    assert!(matches!(chats.read(&turn).await, ChangesRead::TurnNotKept));
}
