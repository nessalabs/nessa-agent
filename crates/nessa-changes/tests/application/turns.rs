use super::*;
use crate::application::{BaseFacts, BlobRead, ComparedWith, Untracked, WorktreeRead};
use crate::domain::{KeptFiles, ObjectFormat, Push, PushCommand, TurnCounts};
use std::collections::BTreeMap;

const FOLDER: &str = "/work";

#[derive(Default)]
struct Folder {
    slow: Mutex<Duration>,
    looks: Mutex<Vec<&'static str>>,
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
    fn look<'a>(&'a self, _: &'a RepositoryRoot) -> ChangesFuture<'a, Look> {
        let slow = *self.slow.lock().unwrap();
        Box::pin(async move {
            self.looks.lock().unwrap().push("looks");
            clock::sleep(slow).await;
            self.looks.lock().unwrap().push("saw");
            Ok(Look {
                tree: id('a'),
                is_whole: true,
            })
        })
    }
    fn keep_start<'a>(
        &'a self,
        repository: &'a RepositoryRoot,
        turn: &'a TurnName,
        start: TurnStart,
        _: &'a Look,
    ) -> ChangesFuture<'a, ()> {
        self.looks.lock().unwrap().push("start");
        self.note_unkept(repository, turn, start)
    }
    fn keep_end<'a>(
        &'a self,
        _: &'a RepositoryRoot,
        turn: &'a TurnName,
        end: TurnEnd,
        look: &'a Look,
    ) -> ChangesFuture<'a, ()> {
        self.looks.lock().unwrap().push("end");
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
    fn note_unkept<'a>(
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
        self.turns.lock().unwrap().insert(turn.clone(), kept);
        done(())
    }
    fn is_started<'a>(
        &'a self,
        _: &'a RepositoryRoot,
        turn: &'a TurnName,
    ) -> ChangesFuture<'a, bool> {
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

fn working(turn: &str) -> WorkingTurn {
    WorkingTurn {
        turn: name(turn),
        execution: turn.into(),
        folder: FOLDER.into(),
        is_own_copy: true,
    }
}

async fn is_kept(turns: &TurnChanges) -> Vec<(String, bool)> {
    let kept = turns.turns(Path::new(FOLDER), "chat").await.unwrap();
    kept.iter()
        .map(|kept| (kept.name.turn().to_owned(), kept.kept.is_some()))
        .collect()
}

#[tokio::test(start_paused = true)]
async fn spec_turnkeep_002_a_slow_folder_does_not_hold_the_turn() {
    let folder = Arc::new(Folder::default());
    *folder.slow.lock().unwrap() = Duration::from_secs(60);
    let turns = kept_in(&folder);
    let asked = clock::now();
    turns.starts(working("one")).await;
    assert_eq!(asked.elapsed(), START_WAIT);
}

#[tokio::test(start_paused = true)]
async fn spec_turnkeep_002_a_late_start_is_dropped() {
    let folder = Arc::new(Folder::default());
    *folder.slow.lock().unwrap() = START_WAIT + Duration::from_secs(1);
    let turns = kept_in(&folder);
    turns.starts(working("one")).await;
    turns.ends(&name("one"), std::future::ready(Vec::new()));
    clock::sleep(Duration::from_secs(20)).await;
    assert!(!folder.looks.lock().unwrap().contains(&"start"));
}

#[tokio::test(start_paused = true)]
async fn spec_turnkeep_001_the_next_start_comes_after_the_last_end() {
    let folder = Arc::new(Folder::default());
    *folder.slow.lock().unwrap() = Duration::from_millis(500);
    let turns = kept_in(&folder);
    turns.starts(working("one")).await;
    turns.ends(&name("one"), std::future::ready(Vec::new()));
    turns.starts(working("two")).await;
    let looks = folder.looks.lock().unwrap().join(" ");
    assert_eq!(looks, "looks saw start looks saw end looks saw start");
}

#[tokio::test(start_paused = true)]
async fn spec_turnkeep_002_an_end_the_next_turn_overtook_is_dropped() {
    let folder = Arc::new(Folder::default());
    let turns = kept_in(&folder);
    turns.starts(working("one")).await;
    *folder.slow.lock().unwrap() = Duration::from_secs(3);
    turns.ends(&name("one"), std::future::ready(Vec::new()));
    turns.starts(working("two")).await;
    clock::sleep(Duration::from_secs(20)).await;
    assert!(!folder.looks.lock().unwrap().contains(&"end"));
    assert_eq!(is_kept(&turns).await, [("one".to_owned(), false)]);
}

#[tokio::test(start_paused = true)]
async fn spec_turnkeep_005_a_list_waits_for_the_turn_that_just_ended() {
    let folder = Arc::new(Folder::default());
    *folder.slow.lock().unwrap() = Duration::from_millis(500);
    let turns = kept_in(&folder);
    turns.starts(working("one")).await;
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
        turns.starts(working(&turn)).await;
        turns.ends(&name(&turn), std::future::ready(Vec::new()));
    }
    let kept = is_kept(&turns).await;
    assert_eq!((kept.len(), kept[0].0.as_str()), (MAX_KEPT_TURNS, "0003"));
}

#[tokio::test(start_paused = true)]
async fn a_turn_that_never_ended_does_not_hide_the_next() {
    let folder = Arc::new(Folder::default());
    let turns = kept_in(&folder);
    turns.starts(working("one")).await;
    turns.starts(working("two")).await;
    turns.ends(&name("two"), std::future::ready(Vec::new()));
    let expected = [("one".to_owned(), false), ("two".to_owned(), true)];
    assert_eq!(is_kept(&turns).await, expected);
}
