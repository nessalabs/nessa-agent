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
    pub skipped: ObjectId,
    pub left_out: BTreeSet<RepoPath>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Renames {
    Found,
    Apart,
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
    fn look<'a>(&'a self, repository: &'a RepositoryRoot, at: u64) -> ChangesFuture<'a, Look>;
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
    fn mark<'a>(
        &'a self,
        repository: &'a RepositoryRoot,
        turn: &'a TurnName,
        start: TurnStart,
    ) -> ChangesFuture<'a, ()>;
    fn resume<'a>(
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
        renames: Renames,
    ) -> ChangesFuture<'a, Tracked>;
    fn forget<'a>(
        &'a self,
        repository: &'a RepositoryRoot,
        turns: &'a [TurnName],
    ) -> ChangesFuture<'a, ()>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnPlace {
    pub folder: PathBuf,
    pub is_own_copy: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChatTurns {
    pub turns: Vec<KeptTurn>,
    pub is_keeping: bool,
}

#[derive(Debug, Clone)]
struct Running {
    id: u64,
    turn: TurnName,
    execution: String,
    place: Place,
    is_own_copy: bool,
    start_is_done: bool,
    agent_ran: bool,
    was_resumed: bool,
    met_others: bool,
    is_forgotten: bool,
    stage: Stage,
}

impl Running {
    fn meets(&self, other: &Self) -> bool {
        self.turn.chat() != other.turn.chat()
            && self.agent_ran
            && other.agent_ran
            && matches!(self.place, Place::In(_))
            && self.place == other.place
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Place {
    BeingRead,
    In(PathBuf),
    NoRepository,
    Unknown,
}

impl Place {
    fn is_known(&self) -> bool {
        matches!(self, Self::In(_) | Self::NoRepository)
    }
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

    pub fn of<R: RepositoryReader + TurnKeeper + 'static>(repository: Arc<R>) -> Arc<Self> {
        Self::new(repository.clone(), repository)
    }

    pub async fn starts<Found>(
        self: &Arc<Self>,
        turn: TurnName,
        execution: String,
        place: impl Fn() -> Found + Send + Sync + 'static,
    ) where
        Found: Future<Output = Result<Option<TurnPlace>, SourceError>> + Send + 'static,
    {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        self.running.send_modify(|running| {
            running.retain(|other| other.turn.chat() != turn.chat() || other.stage != Stage::Runs);
            running.push(Running {
                id,
                turn: turn.clone(),
                execution: execution.clone(),
                place: Place::BeingRead,
                is_own_copy: false,
                start_is_done: false,
                agent_ran: false,
                was_resumed: false,
                met_others: false,
                is_forgotten: false,
                stage: Stage::Runs,
            });
        });
        let name = turn.clone();
        let (kept, answered) = oneshot::channel();
        let (agent_runs, too_late) = watch::channel(false);
        let turns = self.clone();
        tokio::spawn(async move {
            let start = TurnStart {
                execution,
                started: now(),
            };
            let found = turns.finds(id, place()).await;
            let is_found = found.is_ok();
            if !is_found {
                turns.change(id, |running| running.place = Place::Unknown);
            }
            let done = match found {
                Ok(Some(at)) => {
                    turns
                        .keeps_start(id, &at, &turn, start.clone(), &too_late)
                        .await
                }
                Ok(None) => Ok(()),
                Err(error) => Err(error),
            };
            let _ = kept.send(done);
            if !is_found {
                turns.no_longer_runs(id).await;
                turns.marks_late(id, place(), &turn, start).await;
            }
            turns.change(id, |running| running.start_is_done = true);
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
        self.overtakes(|other| other.id != id && other.turn.chat() == name.chat());
        self.change(id, |running| running.agent_ran = true);
    }

    fn overtakes(&self, is_earlier: impl Fn(&Running) -> bool) {
        self.running.send_modify(|running| {
            for other in running.iter_mut().filter(|other| is_earlier(other)) {
                if other.stage == Stage::Ends {
                    other.stage = Stage::Overtaken;
                }
            }
        });
    }

    fn still_ends(&self, id: u64) -> Option<Running> {
        let found = self.find(id).filter(|found| found.stage == Stage::Ends);
        if found.is_none() {
            tracing::warn!("the next turn started before this one was kept");
        }
        found
    }

    async fn finds(
        &self,
        id: u64,
        place: impl Future<Output = Result<Option<TurnPlace>, SourceError>> + Send,
    ) -> Result<Option<RepositoryRoot>, SourceError> {
        let at = place.await?;
        let opened = match &at {
            Some(at) => self.reader.open(&at.folder).await?,
            None => Opened::NotRepository,
        };
        let found = match opened {
            Opened::Repository(repository) => Some(repository),
            _ => None,
        };
        self.change(id, |running| {
            let root = found.as_ref().map(|found| found.root.clone());
            running.place = root.map_or(Place::NoRepository, Place::In);
            running.is_own_copy = at.is_some_and(|at| at.is_own_copy);
        });
        Ok(found)
    }

    async fn no_longer_runs(&self, id: u64) {
        let mut running = self.running.subscribe();
        let is_over = |running: &Vec<Running>| {
            let mut here = running.iter().filter(|other| other.id == id);
            here.all(|other| other.stage != Stage::Runs)
        };
        let _ = running.wait_for(is_over).await;
    }

    async fn marks(
        &self,
        id: u64,
        at: &RepositoryRoot,
        turn: &TurnName,
        start: TurnStart,
    ) -> Result<(), SourceError> {
        self.keeper.mark(at, turn, start).await?;
        if self.find(id).is_some_and(|running| running.is_forgotten) {
            self.keeper.forget(at, std::slice::from_ref(turn)).await?;
        }
        Ok(())
    }

    async fn marks_late(
        &self,
        id: u64,
        place: impl Future<Output = Result<Option<TurnPlace>, SourceError>> + Send,
        turn: &TurnName,
        start: TurnStart,
    ) {
        let marked = match self.finds(id, place).await {
            Ok(Some(at)) => self.marks(id, &at, turn, start).await,
            Ok(None) => Ok(()),
            Err(error) => Err(error),
        };
        if let Err(error) = marked {
            tracing::warn!(
                turn = turn.turn(),
                ?error,
                "a turn could not be told as not kept"
            );
        }
    }

    async fn keeps_start(
        &self,
        id: u64,
        at: &RepositoryRoot,
        turn: &TurnName,
        start: TurnStart,
        too_late: &watch::Receiver<bool>,
    ) -> Result<(), SourceError> {
        self.settled(|other| other == turn).await;
        let was_resumed = {
            let _one = self.one_look(&at.root).await;
            self.overtakes(|other| other.id != id && &other.turn == turn);
            self.keeper.resume(at, turn).await?
        };
        if was_resumed {
            self.change(id, |running| running.was_resumed = true);
            return Ok(());
        }
        self.marks(id, at, turn, start.clone()).await?;
        self.settled_chat(turn.chat()).await;
        let _one = self.one_look(&at.root).await;
        let look = self.keeper.look(at, now()).await?;
        if *too_late.borrow() {
            return Ok(());
        }
        self.keeper.keep_start(at, turn, start, &look).await
    }

    fn change(&self, id: u64, change: impl FnOnce(&mut Running)) {
        self.running.send_modify(|running| {
            let Some(at) = running.iter().position(|other| other.id == id) else {
                return;
            };
            change(&mut running[at]);
            let mine = running[at].clone();
            for other in running.iter_mut().filter(|other| other.meets(&mine)) {
                other.met_others = true;
            }
            running[at].met_others |= running.iter().any(|other| other.meets(&mine));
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
            if let Err(error) = turns.drops_old(id, turn.chat()).await {
                tracing::warn!(
                    turn = turn.turn(),
                    ?error,
                    "a chat's oldest turns were not removed"
                );
            }
            turns.running.send_modify(|running| {
                let was_placed = running
                    .iter()
                    .all(|other| other.id != id || other.place.is_known());
                running.retain(|other| other.id != id);
                for other in running.iter_mut() {
                    let may_have_met = !was_placed || !other.place.is_known();
                    other.met_others |=
                        may_have_met && other.agent_ran && other.turn.chat() != turn.chat();
                }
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
        let is_started = |running: &Vec<Running>| {
            let mut here = running.iter().filter(|other| other.id == id);
            here.all(|other| other.start_is_done)
        };
        let _ = running.wait_for(is_started).await;
        let Some(Place::In(root)) = self.find(id).map(|running| running.place) else {
            return Ok(());
        };
        let Opened::Repository(repository) = self.reader.open(&root).await? else {
            return Ok(());
        };
        let look = {
            let _one = self.one_look(&repository.root).await;
            self.keeper.look(&repository, now()).await?
        };
        let all_placed = self.all_placed(turn.chat()).await;
        let Some(running) = self.still_ends(id) else {
            return Ok(());
        };
        let is_alone = running.is_own_copy
            && !running.met_others
            && all_placed
            && !(running.was_resumed && self.others_since(&repository, turn).await?);
        let own = if !is_alone {
            OwnFiles::Only(self.inside(&repository.root, &reported.await).await)
        } else {
            OwnFiles::All
        };
        let _one = self.one_look(&repository.root).await;
        if self.still_ends(id).is_none() {
            return Ok(());
        }
        let end = TurnEnd {
            execution: running.execution,
            own,
            ended: now(),
        };
        self.keeper.keep_end(&repository, turn, end, &look).await?;
        Ok(())
    }

    async fn drops_old(&self, id: u64, chat: &str) -> Result<(), SourceError> {
        let Some(Place::In(root)) = self.find(id).map(|running| running.place) else {
            return Ok(());
        };
        let Opened::Repository(repository) = self.reader.open(&root).await? else {
            return Ok(());
        };
        let _one = self.one_look(&repository.root).await;
        let kept = self.keeper.turns(&repository, Some(chat)).await?;
        let old = kept.len().saturating_sub(MAX_KEPT_TURNS);
        let old: Vec<TurnName> = kept.into_iter().take(old).map(|kept| kept.name).collect();
        if !old.is_empty() {
            self.keeper.forget(&repository, &old).await?;
        }
        Ok(())
    }

    async fn all_placed(&self, chat: &str) -> bool {
        let mut running = self.running.subscribe();
        let others = |running: &Vec<Running>, place: Place| {
            running
                .iter()
                .any(|other| other.turn.chat() != chat && other.agent_ran && other.place == place)
        };
        let answered = running.wait_for(|running| {
            others(running, Place::Unknown) || !others(running, Place::BeingRead)
        });
        let answered = clock::timeout(START_WAIT, answered).await;
        matches!(answered, Ok(Ok(running)) if !others(&running, Place::Unknown))
    }

    async fn others_since(
        &self,
        repository: &RepositoryRoot,
        name: &TurnName,
    ) -> Result<bool, SourceError> {
        let all = self.keeper.turns(repository, None).await?;
        let started = all.iter().find(|kept| &kept.name == name);
        let started = started.map_or(0, |turn| turn.started);
        Ok(all.iter().any(|other| {
            let last_seen = other.kept.as_ref().map_or(u64::MAX, |kept| kept.ended);
            other.name.chat() != name.chat()
                && other.root == repository.root
                && last_seen >= started
        }))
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

    pub async fn turns(&self, folder: &Path, chat: &str) -> Result<ChatTurns, SourceError> {
        let is_keeping = !self.settled_chat(chat).await;
        let Opened::Repository(repository) = self.reader.open(folder).await? else {
            return Ok(ChatTurns::default());
        };
        let before = self.running.borrow().clone();
        let mut turns = self.keeper.turns(&repository, Some(chat)).await?;
        let now = self.running.borrow();
        let runs = |name: &TurnName| {
            let mut running = before.iter().chain(now.iter());
            running.any(|running| &running.turn == name)
        };
        let still_runs = now.iter().any(|running| running.turn.chat() == chat);
        let has_just_ended = before.iter().any(|running| {
            running.turn.chat() == chat && !now.iter().any(|other| other.id == running.id)
        });
        turns.retain(|kept| !runs(&kept.name));
        Ok(ChatTurns {
            turns,
            is_keeping: is_keeping || still_runs || has_just_ended,
        })
    }

    pub async fn turn(
        &self,
        repository: &RepositoryRoot,
        name: &TurnName,
    ) -> Result<Option<(KeptTurn, Vec<OtherChange>)>, SourceError> {
        if !self.settled_chat(name.chat()).await {
            return Err(SourceError::GitFailed(
                "the turn is still being kept".into(),
            ));
        }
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
            .between(repository, &kept.to, everything, Renames::Apart)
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
                .between(repository, &theirs.from, &theirs.to, Renames::Apart)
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
        self.keeper
            .between(repository, from, to, Renames::Found)
            .await
    }

    pub async fn forget(&self, folder: &Path, chat: &str) -> Result<(), SourceError> {
        self.running.send_modify(|running| {
            for running in running.iter_mut().filter(|other| other.turn.chat() == chat) {
                running.is_forgotten = true;
            }
        });
        self.settled_chat(chat).await;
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

    async fn settled_chat(&self, chat: &str) -> bool {
        self.settled(|turn| turn.chat() == chat).await
    }

    async fn settled(&self, is_asked: impl Fn(&TurnName) -> bool) -> bool {
        let mut running = self.running.subscribe();
        let quiet = running.wait_for(|running| {
            let mut of_it = running.iter().filter(|other| is_asked(&other.turn));
            of_it.all(|other| other.stage == Stage::Runs)
        });
        let quiet = clock::timeout(END_WAIT, quiet).await;
        quiet.is_ok()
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
