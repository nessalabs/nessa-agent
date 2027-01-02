use super::ports::{ChangesFuture, Opened, RepositoryReader, RepositoryRoot, SourceError, Tracked};
use crate::domain::{KeptTurn, ObjectId, OwnFiles, RepoPath, TurnName, MAX_KEPT_TURNS};
use nessa_timer::clock;
use std::collections::{BTreeSet, HashMap};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use tokio::sync::{oneshot, watch, OwnedMutexGuard};

pub const START_WAIT: Duration = Duration::from_secs(2);
pub const END_WAIT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Look {
    pub tree: ObjectId,
    pub is_whole: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnStart {
    pub execution: String,
    pub started: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnEnd {
    pub execution: String,
    pub own: OwnFiles,
    pub ended: u64,
}

pub trait TurnKeeper: Send + Sync {
    fn look<'a>(&'a self, repository: &'a RepositoryRoot) -> ChangesFuture<'a, Look>;
    fn keep_start<'a>(
        &'a self,
        repository: &'a RepositoryRoot,
        turn: &'a TurnName,
        start: TurnStart,
        look: &'a Look,
    ) -> ChangesFuture<'a, ()>;
    fn keep_end<'a>(
        &'a self,
        repository: &'a RepositoryRoot,
        turn: &'a TurnName,
        end: TurnEnd,
        look: &'a Look,
    ) -> ChangesFuture<'a, ()>;
    fn note_unkept<'a>(
        &'a self,
        repository: &'a RepositoryRoot,
        turn: &'a TurnName,
        start: TurnStart,
    ) -> ChangesFuture<'a, ()>;
    fn is_started<'a>(
        &'a self,
        repository: &'a RepositoryRoot,
        turn: &'a TurnName,
    ) -> ChangesFuture<'a, bool>;
    fn turns<'a>(
        &'a self,
        repository: &'a RepositoryRoot,
        chat: Option<&'a str>,
    ) -> ChangesFuture<'a, Vec<KeptTurn>>;
    fn between<'a>(
        &'a self,
        repository: &'a RepositoryRoot,
        from: &'a ObjectId,
        to: &'a ObjectId,
    ) -> ChangesFuture<'a, Tracked>;
    fn forget<'a>(
        &'a self,
        repository: &'a RepositoryRoot,
        turns: &'a [TurnName],
    ) -> ChangesFuture<'a, ()>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkingTurn {
    pub turn: TurnName,
    pub execution: String,
    pub folder: PathBuf,
    pub is_own_copy: bool,
}

#[derive(Debug, Clone)]
struct Running {
    id: u64,
    turn: TurnName,
    execution: String,
    place: Place,
    is_shared: bool,
    stage: Stage,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Place {
    BeingRead,
    In(PathBuf),
    NoRepository,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Runs,
    Ends,
    Overtaken,
}

pub struct TurnChanges {
    reader: Arc<dyn RepositoryReader>,
    keeper: Arc<dyn TurnKeeper>,
    looks: Mutex<HashMap<PathBuf, Arc<tokio::sync::Mutex<()>>>>,
    running: watch::Sender<Vec<Running>>,
    next: AtomicU64,
}

impl TurnChanges {
    pub fn new(reader: Arc<dyn RepositoryReader>, keeper: Arc<dyn TurnKeeper>) -> Arc<Self> {
        Arc::new(Self {
            reader,
            keeper,
            looks: Mutex::default(),
            running: watch::Sender::new(Vec::new()),
            next: AtomicU64::new(0),
        })
    }

    pub async fn starts(self: &Arc<Self>, at: WorkingTurn) {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        self.running.send_modify(|running| {
            running
                .retain(|other| other.turn.chat() != at.turn.chat() || other.stage != Stage::Runs);
            running.push(Running {
                id,
                turn: at.turn.clone(),
                execution: at.execution.clone(),
                place: Place::BeingRead,
                is_shared: !at.is_own_copy,
                stage: Stage::Runs,
            });
        });
        let name = at.turn.clone();
        let (kept, answered) = oneshot::channel();
        let (agent_runs, too_late) = watch::channel(false);
        let turns = self.clone();
        tokio::spawn(async move {
            let done = turns.keeps_start(id, &at, &too_late).await;
            turns.change(id, |running| {
                if running.place == Place::BeingRead {
                    running.place = Place::NoRepository;
                }
            });
            let _ = kept.send(done);
        });
        match clock::timeout(START_WAIT, answered).await {
            Ok(Ok(Ok(()))) => {}
            Ok(Ok(Err(error))) => {
                tracing::warn!(
                    turn = name.turn(),
                    ?error,
                    "the files before a turn were not kept"
                );
            }
            Ok(Err(_)) | Err(_) => {
                tracing::warn!(
                    turn = name.turn(),
                    "a turn started before its files were kept"
                );
            }
        }
        agent_runs.send_replace(true);
        self.running.send_modify(|running| {
            for other in running {
                let is_earlier = other.id != id && other.turn.chat() == name.chat();
                if is_earlier && other.stage == Stage::Ends {
                    other.stage = Stage::Overtaken;
                }
            }
        });
    }

    async fn keeps_start(
        &self,
        id: u64,
        at: &WorkingTurn,
        too_late: &watch::Receiver<bool>,
    ) -> Result<(), SourceError> {
        let Opened::Repository(repository) = self.reader.open(&at.folder).await? else {
            return Ok(());
        };
        self.settled(at.turn.chat()).await;
        let _one = self.one_look(&repository.root).await;
        self.works_in(id, &repository.root);
        if self.keeper.is_started(&repository, &at.turn).await? {
            return Ok(());
        }
        let start = TurnStart {
            execution: at.execution.clone(),
            started: now(),
        };
        match self.keeper.look(&repository).await {
            Ok(look) if !*too_late.borrow() => {
                self.keeper
                    .keep_start(&repository, &at.turn, start, &look)
                    .await
            }
            other => {
                self.keeper
                    .note_unkept(&repository, &at.turn, start)
                    .await?;
                other.map(|_| ())
            }
        }
    }

    fn works_in(&self, id: u64, root: &Path) {
        self.running.send_modify(|running| {
            let here = Place::In(root.to_path_buf());
            let mut is_shared = false;
            for other in running.iter_mut() {
                if other.place == here && other.id != id {
                    other.is_shared = true;
                    is_shared = true;
                }
            }
            if let Some(running) = running.iter_mut().find(|other| other.id == id) {
                running.place = here;
                running.is_shared |= is_shared;
            }
        });
    }

    fn change(&self, id: u64, change: impl FnOnce(&mut Running)) {
        self.running.send_modify(|running| {
            if let Some(running) = running.iter_mut().find(|other| other.id == id) {
                change(running);
            }
        });
    }

    fn find(&self, id: u64) -> Option<Running> {
        let running = self.running.borrow();
        running.iter().find(|other| other.id == id).cloned()
    }

    pub fn ends(
        self: &Arc<Self>,
        turn: &TurnName,
        reported: impl Future<Output = Vec<PathBuf>> + Send + 'static,
    ) {
        let mut ending = None;
        self.running.send_modify(|running| {
            let found = running
                .iter_mut()
                .find(|other| &other.turn == turn && other.stage == Stage::Runs);
            if let Some(running) = found {
                running.stage = Stage::Ends;
                ending = Some(running.id);
            }
        });
        let Some(id) = ending else {
            return;
        };
        let turns = self.clone();
        let turn = turn.clone();
        tokio::spawn(async move {
            if let Err(error) = turns.keeps_end(id, &turn, reported).await {
                tracing::warn!(
                    turn = turn.turn(),
                    ?error,
                    "the files after a turn were not kept"
                );
            }
            turns.running.send_modify(|running| {
                running.retain(|other| other.id != id);
            });
        });
    }

    async fn keeps_end(
        &self,
        id: u64,
        turn: &TurnName,
        reported: impl Future<Output = Vec<PathBuf>> + Send,
    ) -> Result<(), SourceError> {
        let mut running = self.running.subscribe();
        let is_read = |running: &Vec<Running>| {
            let mut here = running.iter().filter(|other| other.id == id);
            here.all(|other| other.place != Place::BeingRead)
        };
        let _ = running.wait_for(is_read).await;
        let Some(Place::In(root)) = self.find(id).map(|running| running.place) else {
            return Ok(());
        };
        let Opened::Repository(repository) = self.reader.open(&root).await? else {
            return Ok(());
        };
        let _one = self.one_look(&repository.root).await;
        let look = self.keeper.look(&repository).await?;
        let Some(running) = self.find(id).filter(|found| found.stage == Stage::Ends) else {
            tracing::warn!(
                turn = turn.turn(),
                "the next turn started before this one was kept"
            );
            return Ok(());
        };
        let own = if running.is_shared {
            OwnFiles::Only(self.inside(&repository.root, &reported.await).await)
        } else {
            OwnFiles::All
        };
        let end = TurnEnd {
            execution: running.execution,
            own,
            ended: now(),
        };
        self.keeper.keep_end(&repository, turn, end, &look).await?;
        let kept = self.keeper.turns(&repository, Some(turn.chat())).await?;
        let old = kept.len().saturating_sub(MAX_KEPT_TURNS);
        let old: Vec<TurnName> = kept.into_iter().take(old).map(|kept| kept.name).collect();
        if !old.is_empty() {
            self.keeper.forget(&repository, &old).await?;
        }
        Ok(())
    }

    async fn inside(&self, root: &Path, reported: &[PathBuf]) -> BTreeSet<RepoPath> {
        let mut own = BTreeSet::new();
        for path in reported {
            let Some((parent, name)) = path.parent().zip(path.file_name()) else {
                continue;
            };
            let place = match self.reader.resolve(parent).await {
                Ok(Some(parent)) => parent.join(name),
                _ => path.clone(),
            };
            let inside = place.strip_prefix(root).ok().and_then(Path::to_str);
            own.extend(inside.and_then(|inside| RepoPath::parse(&inside.replace('\\', "/"))));
        }
        own
    }

    async fn one_look(&self, root: &Path) -> OwnedMutexGuard<()> {
        let look = {
            let mut looks = self.looks.lock().unwrap_or_else(PoisonError::into_inner);
            looks.retain(|_, look| Arc::strong_count(look) > 1);
            looks.entry(root.to_path_buf()).or_default().clone()
        };
        look.lock_owned().await
    }

    pub async fn turns(&self, folder: &Path, chat: &str) -> Result<Vec<KeptTurn>, SourceError> {
        self.settled(chat).await;
        let Opened::Repository(repository) = self.reader.open(folder).await? else {
            return Ok(Vec::new());
        };
        let mut kept = self.keeper.turns(&repository, Some(chat)).await?;
        let running = self.running.borrow();
        kept.retain(|kept| !running.iter().any(|running| running.turn == kept.name));
        Ok(kept)
    }

    pub async fn turn(
        &self,
        repository: &RepositoryRoot,
        name: &TurnName,
    ) -> Result<Option<(KeptTurn, Vec<OtherChange>)>, SourceError> {
        self.settled(name.chat()).await;
        let all = self.keeper.turns(repository, None).await?;
        let Some(turn) = all.iter().find(|kept| &kept.name == name).cloned() else {
            return Ok(None);
        };
        let Some(kept) = turn.kept.as_ref() else {
            return Ok(Some((turn, Vec::new())));
        };
        let Some(everything) = kept.everything.as_ref() else {
            return Ok(Some((turn, Vec::new())));
        };
        let changed = self
            .keeper
            .between(repository, &kept.to, everything)
            .await?;
        let mut others: Vec<OtherChange> = changed
            .rows
            .into_iter()
            .map(|row| OtherChange {
                path: row.path,
                chat: None,
            })
            .collect();
        for other in &all {
            let Some(theirs) = other.kept.as_ref() else {
                continue;
            };
            let is_meanwhile = other.started <= kept.ended && turn.started <= theirs.ended;
            if other.name.chat() == name.chat() || other.root != turn.root || !is_meanwhile {
                continue;
            }
            let files = self
                .keeper
                .between(repository, &theirs.from, &theirs.to)
                .await?;
            let files: BTreeSet<RepoPath> = files.rows.into_iter().map(|row| row.path).collect();
            for mine in others.iter_mut().filter(|mine| mine.chat.is_none()) {
                if files.contains(&mine.path) {
                    mine.chat = Some(other.name.chat().to_owned());
                }
            }
        }
        Ok(Some((turn, others)))
    }

    pub async fn between(
        &self,
        repository: &RepositoryRoot,
        from: &ObjectId,
        to: &ObjectId,
    ) -> Result<Tracked, SourceError> {
        self.keeper.between(repository, from, to).await
    }

    pub async fn forget(&self, folder: &Path, chat: &str) -> Result<(), SourceError> {
        self.settled(chat).await;
        let Opened::Repository(repository) = self.reader.open(folder).await? else {
            return Ok(());
        };
        let _one = self.one_look(&repository.root).await;
        let kept = self.keeper.turns(&repository, Some(chat)).await?;
        let names: Vec<TurnName> = kept.into_iter().map(|kept| kept.name).collect();
        if names.is_empty() {
            return Ok(());
        }
        self.keeper.forget(&repository, &names).await
    }

    async fn settled(&self, chat: &str) {
        let mut running = self.running.subscribe();
        let quiet = running.wait_for(|running| {
            let mut of_it = running.iter().filter(|other| other.turn.chat() == chat);
            of_it.all(|other| other.stage == Stage::Runs)
        });
        let _ = clock::timeout(END_WAIT, quiet).await;
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OtherChange {
    pub path: RepoPath,
    pub chat: Option<String>,
}

fn now() -> u64 {
    let since = clock::wall_now().duration_since(std::time::UNIX_EPOCH);
    since.map_or(0, |since| {
        u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
    })
}

#[cfg(test)]
#[path = "../../tests/application/turns.rs"]
mod tests;
