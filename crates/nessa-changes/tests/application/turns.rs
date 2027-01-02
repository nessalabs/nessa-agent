use super::*;
use crate::application::{BaseFacts, BlobRead, ComparedWith, Untracked, WorktreeRead};
use crate::domain::{KeptFiles, ObjectFormat, Push, PushCommand, TurnCounts};
use std::collections::BTreeMap;

const FOLDER: &str = "/work";

#[derive(Default)]
struct Folder {
    slow: Mutex<Duration>,
    is_full: Mutex<bool>,
    looks: Mutex<Vec<&'static str>>,
    owned: Mutex<Vec<OwnFiles>>,
    started: Mutex<BTreeSet<TurnName>>,
    turns: Mutex<BTreeMap<TurnName, KeptTurn>>,
}

fn id(digit: char) -> ObjectId {
    ObjectId::parse(&digit.to_string().repeat(40)).unwrap()
}

fn done<'a, T: Send + 'a>(value: T) -> ChangesFuture<'a, T> {
    Box::pin(async move { Ok(value) })
}

impl RepositoryReader for Folder {
    fn resolve<'a>(&'a self, folder: &'a Path) -> ChangesFuture<'a, Option<PathBuf>> {
        done(Some(folder.to_path_buf()))
    }
    fn open<'a>(&'a self, folder: &'a Path) -> ChangesFuture<'a, Opened> {
        done(Opened::Repository(RepositoryRoot {
            root: folder.to_path_buf(),
            format: ObjectFormat::Sha1,
        }))
    }
    fn base<'a>(
        &'a self,
        _: &'a RepositoryRoot,
        _: Option<&'a ComparedWith>,
    ) -> ChangesFuture<'a, BaseFacts> {
        unreachable!()
    }
    fn push<'a>(
        &'a self,
        _: &'a RepositoryRoot,
        _: &'a PushCommand,
    ) -> ChangesFuture<'a, Option<Push>> {
        unreachable!()
    }
    fn tracked<'a>(
        &'a self,
        _: &'a RepositoryRoot,
        _: Option<&'a ObjectId>,
    ) -> ChangesFuture<'a, Tracked> {
        unreachable!()
    }
    fn untracked<'a>(&'a self, _: &'a RepositoryRoot, _: usize) -> ChangesFuture<'a, Untracked> {
        unreachable!()
    }
    fn worktree<'a>(
        &'a self,
        _: &'a RepositoryRoot,
        _: &'a RepoPath,
        _: u64,
    ) -> ChangesFuture<'a, WorktreeRead> {
        unreachable!()
    }
    fn hash<'a>(
        &'a self,
        _: &'a RepositoryRoot,
        _: &'a RepoPath,
    ) -> ChangesFuture<'a, Option<ObjectId>> {
        unreachable!()
    }
    fn blob<'a>(
        &'a self,
        _: &'a RepositoryRoot,
        _: &'a ObjectId,
        _: u64,
    ) -> ChangesFuture<'a, BlobRead> {
        unreachable!()
    }
}

impl TurnKeeper for Folder {
    fn look<'a>(&'a self, _: &'a RepositoryRoot, _: u64) -> ChangesFuture<'a, Look> {
        let slow = *self.slow.lock().unwrap();
        Box::pin(async move {
            self.looks.lock().unwrap().push("looks");
            clock::sleep(slow).await;
            self.looks.lock().unwrap().push("saw");
            Ok(Look {
                tree: id('a'),
                skipped: id('0'),
                left_out: BTreeSet::new(),
            })
        })
    }
    fn keep_start<'a>(
        &'a self,
        _: &'a RepositoryRoot,
        turn: &'a TurnName,
        _: TurnStart,
        _: &'a Look,
    ) -> ChangesFuture<'a, ()> {
        self.looks.lock().unwrap().push("start");
        self.started.lock().unwrap().insert(turn.clone());
        done(())
    }
    fn keep_end<'a>(
        &'a self,
        _: &'a RepositoryRoot,
        turn: &'a TurnName,
        end: TurnEnd,
        look: &'a Look,
    ) -> ChangesFuture<'a, ()> {
        self.looks.lock().unwrap().push("end");
        self.owned.lock().unwrap().push(end.own.clone());
        if *self.is_full.lock().unwrap() {
            return Box::pin(async { Err(SourceError::GitFailed("the disk is full".into())) });
        }
        if !self.started.lock().unwrap().contains(turn) {
            return done(());
        }
        let mut turns = self.turns.lock().unwrap();
        turns.get_mut(turn).unwrap().kept = Some(KeptFiles {
            from: id('b'),
            to: look.tree.clone(),
            everything: None,
            ended: end.ended,
            counts: TurnCounts::default(),
            is_whole: true,
        });
        done(())
    }
    fn mark<'a>(
        &'a self,
        repository: &'a RepositoryRoot,
        turn: &'a TurnName,
        start: TurnStart,
    ) -> ChangesFuture<'a, ()> {
        let kept = KeptTurn {
            name: turn.clone(),
            execution: start.execution,
            root: repository.root.clone(),
            started: start.started,
            kept: None,
        };
        self.looks.lock().unwrap().push("mark");
        self.started.lock().unwrap().remove(turn);
        self.turns.lock().unwrap().insert(turn.clone(), kept);
        done(())
    }
    fn resume<'a>(&'a self, _: &'a RepositoryRoot, turn: &'a TurnName) -> ChangesFuture<'a, bool> {
        done(self.turns.lock().unwrap().contains_key(turn))
    }
    fn turns<'a>(
        &'a self,
        _: &'a RepositoryRoot,
        _: Option<&'a str>,
    ) -> ChangesFuture<'a, Vec<KeptTurn>> {
        done(self.turns.lock().unwrap().values().cloned().collect())
    }
    fn between<'a>(
        &'a self,
        _: &'a RepositoryRoot,
        _: &'a ObjectId,
        _: &'a ObjectId,
        _: Renames,
    ) -> ChangesFuture<'a, Tracked> {
        done(Tracked::default())
    }
    fn forget<'a>(&'a self, _: &'a RepositoryRoot, names: &'a [TurnName]) -> ChangesFuture<'a, ()> {
        let mut turns = self.turns.lock().unwrap();
        turns.retain(|name, _| !names.contains(name));
        done(())
    }
}

fn kept_in(folder: &Arc<Folder>) -> Arc<TurnChanges> {
    TurnChanges::new(folder.clone(), folder.clone())
}

fn name(turn: &str) -> TurnName {
    TurnName::new("chat", turn).unwrap()
}

fn here() -> TurnPlace {
    TurnPlace {
        folder: FOLDER.into(),
        is_own_copy: true,
    }
}

async fn starts(turns: &Arc<TurnChanges>, turn: &str) {
    let at = || std::future::ready(Ok(Some(here())));
    turns.starts(name(turn), turn.into(), at).await;
}

async fn is_kept(turns: &TurnChanges) -> Vec<(String, bool)> {
    let kept = turns.turns(Path::new(FOLDER), "chat").await.unwrap();
    kept.turns
        .iter()
        .map(|kept| (kept.name.turn().to_owned(), kept.kept.is_some()))
        .collect()
}

#[tokio::test(start_paused = true)]
async fn spec_turnkeep_002_a_slow_folder_does_not_hold_the_turn() {
    let folder = Arc::new(Folder::default());
    *folder.slow.lock().unwrap() = Duration::from_secs(60);
    let turns = kept_in(&folder);
    let asked = clock::now();
    starts(&turns, "one").await;
    assert_eq!(asked.elapsed(), START_WAIT);
}

#[tokio::test(start_paused = true)]
async fn spec_turnkeep_002_a_late_start_is_dropped() {
    let folder = Arc::new(Folder::default());
    *folder.slow.lock().unwrap() = START_WAIT + Duration::from_secs(1);
    let turns = kept_in(&folder);
    starts(&turns, "one").await;
    turns.ends(&name("one"), std::future::ready(Vec::new()));
    clock::sleep(Duration::from_secs(20)).await;
    assert!(!folder.looks.lock().unwrap().contains(&"start"));
}

#[tokio::test(start_paused = true)]
async fn spec_turnkeep_001_the_next_start_comes_after_the_last_end() {
    let folder = Arc::new(Folder::default());
    *folder.slow.lock().unwrap() = Duration::from_millis(500);
    let turns = kept_in(&folder);
    starts(&turns, "one").await;
    turns.ends(&name("one"), std::future::ready(Vec::new()));
    starts(&turns, "two").await;
    let mut looks = folder.looks.lock().unwrap().clone();
    looks.retain(|step| *step != "mark");
    assert_eq!(
        looks.join(" "),
        "looks saw start looks saw end looks saw start"
    );
}

#[tokio::test(start_paused = true)]
async fn spec_turnkeep_002_an_end_the_next_turn_overtook_is_dropped() {
    let folder = Arc::new(Folder::default());
    let turns = kept_in(&folder);
    starts(&turns, "one").await;
    *folder.slow.lock().unwrap() = Duration::from_secs(3);
    turns.ends(&name("one"), std::future::ready(Vec::new()));
    starts(&turns, "two").await;
    clock::sleep(Duration::from_secs(20)).await;
    assert!(!folder.looks.lock().unwrap().contains(&"end"));
    assert_eq!(is_kept(&turns).await, [("one".to_owned(), false)]);
}

#[tokio::test(start_paused = true)]
async fn spec_turnkeep_001_a_late_end_does_not_close_the_turn_that_went_on() {
    let folder = Arc::new(Folder::default());
    let turns = kept_in(&folder);
    let shared = || {
        let is_own_copy = false;
        let folder = FOLDER.into();
        std::future::ready(Ok(Some(TurnPlace {
            folder,
            is_own_copy,
        })))
    };
    let ended = || folder.looks.lock().unwrap().contains(&"end");
    turns.starts(name("one"), "one".into(), shared).await;
    let (report, reported) = tokio::sync::oneshot::channel();
    turns.ends(&name("one"), async { reported.await.unwrap_or_default() });
    turns.starts(name("one"), "again".into(), shared).await;
    clock::sleep(END_WAIT + Duration::from_secs(1)).await;
    report.send(Vec::new()).unwrap();
    clock::sleep(Duration::from_secs(1)).await;
    assert!(!ended());
    turns.ends(&name("one"), std::future::ready(Vec::new()));
    assert_eq!(is_kept(&turns).await, [("one".to_owned(), true)]);
    assert!(ended());
}

#[tokio::test(start_paused = true)]
async fn spec_turnkeep_005_a_list_waits_for_the_turn_that_just_ended() {
    let folder = Arc::new(Folder::default());
    *folder.slow.lock().unwrap() = Duration::from_millis(500);
    let turns = kept_in(&folder);
    starts(&turns, "one").await;
    assert_eq!(is_kept(&turns).await, []);
    turns.ends(&name("one"), std::future::ready(Vec::new()));
    assert_eq!(is_kept(&turns).await, [("one".to_owned(), true)]);
}

#[tokio::test(start_paused = true)]
async fn spec_turnkeep_006_old_turns_go() {
    let folder = Arc::new(Folder::default());
    let turns = kept_in(&folder);
    for turn in 0..MAX_KEPT_TURNS + 3 {
        let turn = format!("{turn:04}");
        starts(&turns, &turn).await;
        turns.ends(&name(&turn), std::future::ready(Vec::new()));
    }
    let kept = is_kept(&turns).await;
    assert_eq!((kept.len(), kept[0].0.as_str()), (MAX_KEPT_TURNS, "0003"));
}

#[tokio::test(start_paused = true)]
async fn spec_turnkeep_006_turns_that_were_not_kept_go_too() {
    let folder = Arc::new(Folder::default());
    *folder.is_full.lock().unwrap() = true;
    let turns = kept_in(&folder);
    for turn in 0..MAX_KEPT_TURNS + 3 {
        let turn = format!("{turn:04}");
        starts(&turns, &turn).await;
        turns.ends(&name(&turn), std::future::ready(Vec::new()));
    }
    let kept = is_kept(&turns).await;
    assert_eq!(
        (kept.len(), &kept[0]),
        (MAX_KEPT_TURNS, &("0003".into(), false))
    );
}

#[tokio::test(start_paused = true)]
async fn spec_turnkeep_006_turns_the_next_one_overtook_go_too() {
    let folder = Arc::new(Folder::default());
    let turns = kept_in(&folder);
    *folder.slow.lock().unwrap() = Duration::from_secs(60);
    for turn in 0..MAX_KEPT_TURNS + 3 {
        let turn = format!("{turn:04}");
        starts(&turns, &turn).await;
        turns.ends(&name(&turn), std::future::ready(Vec::new()));
    }
    clock::sleep(Duration::from_secs(60 * 60 * 24)).await;
    let kept = is_kept(&turns).await;
    assert_eq!((kept.len(), kept[0].0.as_str()), (MAX_KEPT_TURNS, "0003"));
}

#[tokio::test(start_paused = true)]
async fn a_turn_that_never_ended_does_not_hide_the_next() {
    let folder = Arc::new(Folder::default());
    let turns = kept_in(&folder);
    starts(&turns, "one").await;
    starts(&turns, "two").await;
    turns.ends(&name("two"), std::future::ready(Vec::new()));
    let expected = [("one".to_owned(), false), ("two".to_owned(), true)];
    assert_eq!(is_kept(&turns).await, expected);
}

#[tokio::test(start_paused = true)]
async fn spec_turnkeep_005_a_list_says_that_a_turn_is_still_being_kept() {
    let folder = Arc::new(Folder::default());
    let turns = kept_in(&folder);
    starts(&turns, "one").await;
    *folder.slow.lock().unwrap() = END_WAIT + Duration::from_secs(1);
    turns.ends(&name("one"), std::future::ready(Vec::new()));
    let told = turns.turns(Path::new(FOLDER), "chat").await.unwrap();
    assert_eq!((told.turns, told.is_keeping), (Vec::new(), true));
    let repository = RepositoryRoot {
        root: FOLDER.into(),
        format: ObjectFormat::Sha1,
    };
    clock::sleep(Duration::from_secs(20)).await;
    assert!(turns
        .turn(&repository, &name("one"))
        .await
        .unwrap()
        .is_some());
    assert_eq!(is_kept(&turns).await, [("one".to_owned(), true)]);
}

fn only_reported() -> OwnFiles {
    OwnFiles::Only(BTreeSet::new())
}

#[tokio::test(start_paused = true)]
async fn spec_turnkeep_004_an_agent_that_did_not_wait_for_its_files_still_shares_the_copy() {
    let folder = Arc::new(Folder::default());
    let turns = kept_in(&folder);
    starts(&turns, "one").await;
    *folder.slow.lock().unwrap() = Duration::from_secs(3);
    turns.ends(&name("one"), std::future::ready(Vec::new()));
    let other = TurnName::new("other", "two").unwrap();
    let at = || std::future::ready(Ok(Some(here())));
    turns.starts(other, "two".into(), at).await;
    clock::sleep(Duration::from_secs(20)).await;
    assert_eq!(*folder.owned.lock().unwrap(), [only_reported()]);
}

#[tokio::test(start_paused = true)]
async fn spec_turnkeep_004_a_turn_in_an_unknown_place_may_share_the_copy() {
    let folder = Arc::new(Folder::default());
    let turns = kept_in(&folder);
    starts(&turns, "one").await;
    let other = TurnName::new("other", "two").unwrap();
    turns
        .starts(other, "two".into(), std::future::pending)
        .await;
    turns.ends(&name("one"), std::future::ready(Vec::new()));
    clock::sleep(Duration::from_secs(20)).await;
    assert_eq!(*folder.owned.lock().unwrap(), [only_reported()]);
}

#[tokio::test(start_paused = true)]
async fn spec_turnkeep_004_one_turn_after_another_in_a_copy_is_alone_in_it() {
    let folder = Arc::new(Folder::default());
    let turns = kept_in(&folder);
    for turn in ["one", "two"] {
        starts(&turns, turn).await;
        turns.ends(&name(turn), std::future::ready(Vec::new()));
    }
    assert_eq!(is_kept(&turns).await.len(), 2);
    assert_eq!(
        *folder.owned.lock().unwrap(),
        [OwnFiles::All, OwnFiles::All]
    );
}

#[tokio::test(start_paused = true)]
async fn spec_turnkeep_002_a_folder_found_late_is_told_as_not_kept() {
    let folder = Arc::new(Folder::default());
    let turns = kept_in(&folder);
    let at = || async {
        clock::sleep(START_WAIT + Duration::from_secs(1)).await;
        Ok(Some(here()))
    };
    turns.starts(name("one"), "one".into(), at).await;
    turns.ends(&name("one"), std::future::ready(Vec::new()));
    clock::sleep(Duration::from_secs(20)).await;
    assert_eq!(is_kept(&turns).await, [("one".to_owned(), false)]);
}

#[tokio::test(start_paused = true)]
async fn spec_turnkeep_004_a_turn_placed_after_the_other_was_kept_still_met_it() {
    let folder = Arc::new(Folder::default());
    let turns = kept_in(&folder);
    starts(&turns, "one").await;
    let other = TurnName::new("other", "two").unwrap();
    let at = || async {
        clock::sleep(Duration::from_secs(10)).await;
        Ok(Some(here()))
    };
    turns.starts(other.clone(), "two".into(), at).await;
    turns.ends(&name("one"), std::future::ready(Vec::new()));
    clock::sleep(Duration::from_secs(5)).await;
    let met = turns.running.borrow().iter().any(|other| other.met_others);
    assert!(met);
}

#[tokio::test(start_paused = true)]
async fn spec_turnkeep_004_a_slow_start_is_written_before_the_agent_runs() {
    let folder = Arc::new(Folder::default());
    *folder.slow.lock().unwrap() = Duration::from_secs(60);
    let turns = kept_in(&folder);
    starts(&turns, "one").await;
    assert!(folder.turns.lock().unwrap().contains_key(&name("one")));
    *folder.slow.lock().unwrap() = Duration::ZERO;
    let mine = TurnName::new("mine", "two").unwrap();
    let at = || std::future::ready(Ok(Some(here())));
    kept_in(&folder)
        .starts(mine.clone(), "two".into(), at)
        .await;
    let after_a_stop = kept_in(&folder);
    after_a_stop.starts(mine.clone(), "two".into(), at).await;
    after_a_stop.ends(&mine, std::future::ready(Vec::new()));
    clock::sleep(Duration::from_secs(1)).await;
    assert_eq!(*folder.owned.lock().unwrap(), [only_reported()]);
}

#[tokio::test(start_paused = true)]
async fn spec_turnkeep_004_a_turn_whose_folder_was_never_read_may_share_the_copy() {
    let folder = Arc::new(Folder::default());
    let turns = kept_in(&folder);
    starts(&turns, "one").await;
    let other = TurnName::new("other", "two").unwrap();
    let unread = || std::future::ready(Err(SourceError::GitFailed("no".into())));
    turns.starts(other.clone(), "two".into(), unread).await;
    turns.ends(&other, std::future::ready(Vec::new()));
    clock::sleep(Duration::from_secs(1)).await;
    turns.ends(&name("one"), std::future::ready(Vec::new()));
    clock::sleep(Duration::from_secs(20)).await;
    assert_eq!(*folder.owned.lock().unwrap(), [only_reported()]);
}

#[tokio::test(start_paused = true)]
async fn spec_turnkeep_006_a_chat_deleted_while_its_folder_is_looked_for_leaves_nothing() {
    let folder = Arc::new(Folder::default());
    let turns = kept_in(&folder);
    let at = || async {
        clock::sleep(Duration::from_secs(10)).await;
        Ok(Some(here()))
    };
    turns.starts(name("one"), "one".into(), at).await;
    turns.ends(&name("one"), std::future::ready(Vec::new()));
    turns.forget(Path::new(FOLDER), "chat").await.unwrap();
    clock::sleep(Duration::from_secs(20)).await;
    assert!(folder.turns.lock().unwrap().is_empty());
}

#[tokio::test(start_paused = true)]
async fn spec_turnkeep_002_a_neighbour_whose_folder_can_not_be_read_holds_nobody_up() {
    let folder = Arc::new(Folder::default());
    let turns = kept_in(&folder);
    let other = TurnName::new("other", "two").unwrap();
    let unread = || std::future::ready(Err(SourceError::GitFailed("no".into())));
    turns.starts(other, "two".into(), unread).await;
    let asked = clock::now();
    for turn in ["one", "two"] {
        starts(&turns, turn).await;
        turns.ends(&name(turn), std::future::ready(Vec::new()));
    }
    let expected = [("one".to_owned(), true), ("two".to_owned(), true)];
    assert_eq!(is_kept(&turns).await, expected);
    assert_eq!(asked.elapsed(), Duration::ZERO);
    assert_eq!(
        *folder.owned.lock().unwrap(),
        [only_reported(), only_reported()]
    );
}
