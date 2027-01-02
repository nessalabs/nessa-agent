use super::*;
use crate::look::{index_name, INDEX_AGE_MS, LOCK_AGE_MS};
use nessa_changes::application::{Look, SourceError, TurnEnd, TurnStart};
use nessa_changes::domain::OwnFiles;
use std::os::unix::fs::PermissionsExt;
use std::time::UNIX_EPOCH;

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
    let marked = chats.reader.mark(&root, &turn, start.clone()).await;
    marked.unwrap();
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

#[tokio::test]
async fn spec_turnkeep_003_a_shared_repository_stays_shared() {
    let chats = repository();
    git(chats.path(), &["config", "core.sharedRepository", "group"]);
    let objects = chats.path().join(".git/objects");
    let before: BTreeSet<_> = folders_in(&objects);
    for nth in 0..20 {
        write(
            chats.path(),
            &format!("new{nth}"),
            format!("{nth}").as_bytes(),
        );
    }
    one_turn(&chats, |root| write(root, "a.txt", b"mine\n")).await;
    let made: Vec<_> = folders_in(&objects).difference(&before).cloned().collect();
    assert!(!made.is_empty());
    for folder in made {
        let mode = std::fs::metadata(&folder).unwrap().permissions().mode();
        assert_eq!(mode & 0o2070, 0o2070, "{folder:?}");
    }
}

fn folders_in(folder: &Path) -> BTreeSet<PathBuf> {
    let entries = std::fs::read_dir(folder).unwrap();
    entries.map(|entry| entry.unwrap().path()).collect()
}

#[tokio::test]
async fn spec_turnkeep_001_a_tracked_file_leaves_an_ignored_folder() {
    let chats = repository();
    write(chats.path(), ".gitignore", b"dist/\n");
    write(chats.path(), "dist/keep.js", b"keep\n");
    write(chats.path(), "dist/out.js", b"out\n");
    git(chats.path(), &["add", "-f", "dist/keep.js"]);
    let ready = one_turn(&chats, |root| {
        std::fs::rename(root.join("dist/keep.js"), root.join("moved.js")).unwrap();
    })
    .await;
    let row = &ready.listing.files()[0];
    assert_eq!(paths(&ready), ["moved.js"]);
    assert_eq!(
        row.old_path.as_ref().map(RepoPath::as_str),
        Some("dist/keep.js")
    );
    assert!(is_whole(&ready));
}

#[tokio::test]
async fn spec_turnkeep_001_a_tracked_file_ignored_by_the_computer_is_told() {
    let chats = repository();
    write(chats.path(), ".idea/x", b"1\n");
    git(chats.path(), &["add", ".idea/x"]);
    write(chats.path(), ".git/everywhere", b".idea/\n");
    let ignores = chats.path().join(".git/everywhere");
    git(
        chats.path(),
        &["config", "core.excludesFile", ignores.to_str().unwrap()],
    );
    let ready = one_turn(&chats, |root| write(root, ".idea/x", b"2\n")).await;
    assert_eq!(paths(&ready), [".idea/x"]);
}

async fn look(chats: &Chats, at: u64) -> Look {
    let Opened::Repository(root) = chats.reader.open(chats.path()).await.unwrap() else {
        panic!("a repository")
    };
    chats.reader.look(&root, at).await.unwrap()
}

#[tokio::test]
async fn spec_turnkeep_003_a_look_does_not_depend_on_the_looks_before() {
    let chats = repository();
    write(chats.path(), "a.bin", b"small");
    write(chats.path(), "d/x", b"1\n");
    look(&chats, 1).await;
    for large in ["a.bin", "b.bin"] {
        let file = File::create(chats.path().join(large)).unwrap();
        file.set_len(MAX_KEPT_FILE_BYTES + 1).unwrap();
    }
    git(&chats.path().join("d"), &["init", "-q"]);
    write(chats.path(), "d/new", b"2\n");
    let after_others = look(&chats, 1).await;
    assert_eq!(look(&chats, 1).await, after_others);
    assert_eq!(look(&chats, INDEX_AGE_MS + 1).await, after_others);
}

#[tokio::test]
async fn spec_turnkeep_003_what_a_killed_look_left_is_cleared() {
    let chats = repository();
    let killed_at = 5 * INDEX_AGE_MS;
    let left = chats
        .path()
        .join(format!(".git/nessa-turns-index-{killed_at}-AbC.lock"));
    std::fs::write(&left, "").unwrap();
    look(&chats, killed_at + LOCK_AGE_MS).await;
    assert!(left.exists(), "another look may be using it");
    look(&chats, killed_at + LOCK_AGE_MS + 1).await;
    assert!(!left.exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_turnkeep_003_two_gateways_look_at_one_repository() {
    let chats = repository();
    for nth in 0..40 {
        write(chats.path(), &format!("many/{nth}"), b"1\n");
    }
    let at = 9 * INDEX_AGE_MS;
    let seen = look(&chats, at).await;
    let kept = chats.path().join(".git").join(index_name(at));
    for _ in 0..8 {
        let index = File::options().write(true).open(&kept).unwrap();
        index.set_modified(UNIX_EPOCH).unwrap();
        let (one, two, three) = tokio::join!(look(&chats, at), look(&chats, at), look(&chats, at));
        assert_eq!([&one, &two, &three], [&seen; 3]);
    }
}

#[tokio::test]
async fn spec_turnkeep_003_an_absorbed_repository_is_not_new() {
    let chats = repository();
    for (folder, file) in [("sub", "sub/a.txt"), ("vendor", "vendor/v.c")] {
        write(chats.path(), file, b"was there\n");
        git(&chats.path().join(folder), &["init", "-q"]);
        git(&chats.path().join(folder), &["add", "."]);
        git(&chats.path().join(folder), &["commit", "-qm", "inside"]);
        git(chats.path(), &["add", folder]);
    }
    let ready = one_turn(&chats, |root| {
        for folder in ["sub", "vendor"] {
            git(root, &["rm", "-qf", "--cached", folder]);
            std::fs::remove_dir_all(root.join(folder).join(".git")).unwrap();
        }
    })
    .await;
    assert!(paths(&ready).is_empty(), "{:?}", paths(&ready));
    assert!(!is_whole(&ready));
}

#[tokio::test]
async fn spec_turnkeep_001_a_file_that_becomes_a_folder_has_new_files() {
    let chats = repository();
    std::fs::remove_file(chats.path().join("b.txt")).unwrap();
    write(chats.path(), "b.txt/one", b"1\n");
    let ready = one_turn(&chats, |root| write(root, "b.txt/two", b"2\n")).await;
    assert_eq!(paths(&ready), ["b.txt/two"]);
    assert!(is_whole(&ready));
}

fn unread() -> SourceError {
    SourceError::GitFailed("the folder can't be read".into())
}

#[tokio::test]
async fn spec_turnkeep_002_a_folder_that_could_not_be_read_is_told_as_not_kept() {
    let chats = repository();
    let turn = name("chat", "one");
    chats.starts(&turn, true).await;
    write(chats.path(), "a.txt", b"first\n");
    chats.ends(&turn, &[]);
    assert_eq!(chats.files(&turn).await, ["a.txt"]);
    let at = TurnPlace {
        folder: chats.path().to_path_buf(),
        is_own_copy: true,
    };
    let asked = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let place = move || {
        let was_asked = asked.swap(true, std::sync::atomic::Ordering::SeqCst);
        let at = at.clone();
        std::future::ready(was_asked.then_some(Some(at)).ok_or_else(unread))
    };
    chats
        .turns
        .starts(turn.clone(), "again".into(), place)
        .await;
    write(chats.path(), "b.txt", b"second\n");
    chats.ends(&turn, &[]);
    assert!(matches!(chats.read(&turn).await, ChangesRead::TurnNotKept));
}
