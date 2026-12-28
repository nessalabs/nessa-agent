use super::{SourceError, SourceFuture, WallClock};
use crate::domain::{GithubIssueRef, IssueId, LinkedWork, ProjectId};
use nessa_auth_ports::domain::Owner;
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, PoisonError};
use tokio::sync::Semaphore;

pub use nessa_issues_core::linked_work::{
    Refresh, SignInMark, MAX_FETCHES, MAX_HELD, MAX_MARKED_REPOSITORIES,
};

pub const FRESH_WHILE_RUNNING_MS: i64 =
    nessa_issues_core::linked_work::FRESH_WHILE_RUNNING_MS as i64;
pub const FRESH_MS: i64 = nessa_issues_core::linked_work::FRESH_MS as i64;
pub const REFRESH_FLOOR_MS: i64 = nessa_issues_core::linked_work::REFRESH_FLOOR_MS as i64;
pub const RATE_LIMIT_PAUSE_MS: i64 = nessa_issues_core::linked_work::RATE_LIMIT_PAUSE_MS as i64;

pub const LINKED_WORK_EVENTS: [&str; 5] = [
    "pull_request",
    "check_run",
    "check_suite",
    "workflow_run",
    "pull_request_review",
];

pub trait LinkedWorkSource: Send + Sync {
    fn generation(&self) -> Option<SignInMark>;
    fn read<'a>(&'a self, links: &'a [GithubIssueRef]) -> SourceFuture<'a, LinkedWork>;
}

pub trait LinkedWorkNotifier: Send + Sync {
    fn changed(&self, owner: &Owner, project: &ProjectId);
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkedRead {
    pub work: LinkedWork,
    pub read_at: i64,
    pub fresh: bool,
    pub retry_at: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkedError {
    NotConnected,
    Unauthorized,
    Unreachable,
    RateLimited { retry_at: i64 },
}

type Key = (Owner, String);

struct Held {
    owner: Owner,
    project: ProjectId,
    links: Vec<GithubIssueRef>,
    work: LinkedWork,
    read_at: i64,
    generation: SignInMark,
    mark: u64,
    repositories: Vec<String>,
}

fn repository_key(owner: &str, repository: &str) -> String {
    format!("{owner}/{repository}").to_ascii_lowercase()
}

fn repositories_of(links: &[GithubIssueRef], work: &LinkedWork) -> Vec<String> {
    let mut repositories: Vec<String> = Vec::new();
    let references = links
        .iter()
        .chain(work.pulls.iter().map(|pull| &pull.reference))
        .chain(work.issues.iter().map(|issue| &issue.reference));
    for reference in references {
        let repository = repository_key(reference.owner(), reference.repository());
        if !repositories.contains(&repository) {
            repositories.push(repository);
        }
    }
    repositories
}

#[derive(Default)]
struct State {
    held: HashMap<Key, Held>,
    order: VecDeque<Key>,
    flights: HashMap<Key, Arc<tokio::sync::Mutex<()>>>,
    limited_until: i64,
    seq: u64,
    changes: HashMap<Key, VecDeque<(u64, IssueId)>>,
    hooks: u64,
    marks: HashMap<String, u64>,
    marks_floor: u64,
}

impl State {
    fn marked(&self, held: &Held) -> bool {
        held.repositories.iter().any(|repository| {
            let mark = self
                .marks
                .get(repository)
                .copied()
                .unwrap_or(self.marks_floor);
            mark > held.mark
        })
    }

    fn record_change(&mut self, owner: &Owner, project: &ProjectId, issue: IssueId) {
        self.seq += 1;
        let seq = self.seq;
        let changes = self.changes.entry(project_key(owner, project)).or_default();
        changes.retain(|(_, known)| *known != issue);
        changes.push_back((seq, issue));
        while changes.len() > MAX_HELD {
            changes.pop_front();
        }
    }
}

pub struct LinkedWorkReads {
    source: Arc<dyn LinkedWorkSource>,
    clock: Arc<dyn WallClock>,
    notifier: Arc<dyn LinkedWorkNotifier>,
    fetches: Semaphore,
    state: Mutex<State>,
}

fn key(owner: &Owner, issue: &IssueId) -> Key {
    (owner.clone(), issue.as_str().to_owned())
}

fn project_key(owner: &Owner, project: &ProjectId) -> Key {
    (owner.clone(), project.as_str().to_owned())
}

struct Asked<'a> {
    owner: &'a Owner,
    project: &'a ProjectId,
    issue: &'a IssueId,
    key: Key,
    links: &'a [GithubIssueRef],
}

enum Look {
    Answer(LinkedRead),
    Limited(i64),
    Fetch,
    SignedOut,
}

impl LinkedWorkReads {
    pub fn new(
        source: Arc<dyn LinkedWorkSource>,
        clock: Arc<dyn WallClock>,
        notifier: Arc<dyn LinkedWorkNotifier>,
    ) -> Self {
        Self {
            source,
            clock,
            notifier,
            fetches: Semaphore::new(MAX_FETCHES),
            state: Mutex::new(State::default()),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn github_event(&self, owner: &str, repository: &str) {
        let repo = repository_key(owner, repository);
        let mut told: Vec<(Owner, ProjectId)> = Vec::new();
        {
            let mut state = self.lock();
            let newly: Vec<(Owner, ProjectId, IssueId)> = state
                .held
                .iter()
                .filter(|(_, held)| !state.marked(held) && held.repositories.contains(&repo))
                .filter_map(|((_, issue), held)| {
                    Some((
                        held.owner.clone(),
                        held.project.clone(),
                        IssueId::new(issue).ok()?,
                    ))
                })
                .collect();
            state.hooks += 1;
            let mark = state.hooks;
            state.marks.insert(repo, mark);
            while state.marks.len() > MAX_MARKED_REPOSITORIES {
                let Some((oldest, at)) = state
                    .marks
                    .iter()
                    .min_by_key(|(_, at)| **at)
                    .map(|(name, at)| (name.clone(), *at))
                else {
                    break;
                };
                state.marks.remove(&oldest);
                state.marks_floor = state.marks_floor.max(at);
            }
            for (owner, project, issue) in newly {
                state.record_change(&owner, &project, issue);
                if !told.contains(&(owner.clone(), project.clone())) {
                    told.push((owner, project));
                }
            }
        }
        for (owner, project) in told {
            self.notifier.changed(&owner, &project);
        }
    }

    pub fn newest_changes(&self, owner: &Owner, project: &ProjectId) -> Vec<(IssueId, u64)> {
        let state = self.lock();
        let changes = state.changes.get(&project_key(owner, project));
        let newest = changes.into_iter().flatten().rev();
        newest.map(|(seq, issue)| (issue.clone(), *seq)).collect()
    }

    fn fence(state: &mut State, generation: Option<SignInMark>) {
        match generation {
            None => {
                state.held.clear();
                state.order.clear();
            }
            Some(current) => {
                state.held.retain(|_, held| held.generation == current);
                let held = &state.held;
                state.order.retain(|key| held.contains_key(key));
            }
        }
    }

    fn look(
        &self,
        key: &Key,
        links: &[GithubIssueRef],
        refresh: Refresh,
        generation: SignInMark,
    ) -> Look {
        let now = self.clock.now_millis();
        let mut state = self.lock();
        let current = self.source.generation();
        Self::fence(&mut state, current);
        let held = state.held.get(key).filter(|held| held.links == links);
        let held_meta = held.map(|held| nessa_issues_core::linked_work::HeldMeta {
            read_at: u64::try_from(held.read_at).unwrap_or(0),
            running: held.work.running(),
            marked: state.marked(held),
        });
        let now_u64 = u64::try_from(now).unwrap_or(0);
        let limited_until_u64 = u64::try_from(state.limited_until).unwrap_or(0);
        match nessa_issues_core::linked_work::decide_cache_lookup(
            current,
            generation,
            now_u64,
            limited_until_u64,
            held_meta,
            refresh,
        ) {
            nessa_issues_core::linked_work::CacheDecision::SignedOut => Look::SignedOut,
            nessa_issues_core::linked_work::CacheDecision::ServeFresh => {
                let held = held.expect("ServeFresh requires held entry");
                Look::Answer(LinkedRead {
                    work: held.work.clone(),
                    read_at: held.read_at,
                    fresh: true,
                    retry_at: None,
                })
            }
            nessa_issues_core::linked_work::CacheDecision::ServeStaleRateLimited { .. } => {
                let held = held.expect("ServeStaleRateLimited requires held entry");
                Look::Answer(LinkedRead {
                    work: held.work.clone(),
                    read_at: held.read_at,
                    fresh: false,
                    retry_at: Some(state.limited_until),
                })
            }
            nessa_issues_core::linked_work::CacheDecision::RateLimited { .. } => {
                Look::Limited(state.limited_until)
            }
            nessa_issues_core::linked_work::CacheDecision::Fetch => Look::Fetch,
        }
    }

    fn flight(&self, key: &Key) -> Arc<tokio::sync::Mutex<()>> {
        let mut state = self.lock();
        state
            .flights
            .retain(|_, flight| Arc::strong_count(flight) > 1);
        state.flights.entry(key.clone()).or_default().clone()
    }

    fn held_answer(&self, key: &Key, links: &[GithubIssueRef]) -> Option<LinkedRead> {
        let state = self.lock();
        state
            .held
            .get(key)
            .filter(|held| held.links == links)
            .map(|held| LinkedRead {
                work: held.work.clone(),
                read_at: held.read_at,
                fresh: false,
                retry_at: None,
            })
    }

    pub async fn read(
        &self,
        owner: &Owner,
        project: &ProjectId,
        issue: &IssueId,
        links: &[GithubIssueRef],
        refresh: Refresh,
    ) -> Result<LinkedRead, LinkedError> {
        let Some(generation) = self.source.generation() else {
            Self::fence(&mut self.lock(), None);
            return Err(LinkedError::NotConnected);
        };
        let key = key(owner, issue);
        match self.look(&key, links, refresh, generation) {
            Look::Answer(read) => return Ok(read),
            Look::Limited(retry_at) => return Err(LinkedError::RateLimited { retry_at }),
            Look::SignedOut => return Err(LinkedError::NotConnected),
            Look::Fetch => {}
        }
        let flight = self.flight(&key);
        let _flight = flight.lock().await;
        match self.look(&key, links, refresh, generation) {
            Look::Answer(read) if read.fresh || read.retry_at.is_some() => return Ok(read),
            Look::Limited(retry_at) => return Err(LinkedError::RateLimited { retry_at }),
            Look::SignedOut => return Err(LinkedError::NotConnected),
            Look::Answer(_) | Look::Fetch => {}
        }
        let read = {
            let _permit = self
                .fetches
                .acquire()
                .await
                .map_err(|_| LinkedError::Unreachable)?;
            match self.look(&key, links, refresh, generation) {
                Look::Answer(read) if read.fresh || read.retry_at.is_some() => return Ok(read),
                Look::Limited(retry_at) => return Err(LinkedError::RateLimited { retry_at }),
                Look::SignedOut => return Err(LinkedError::NotConnected),
                Look::Answer(_) | Look::Fetch => {}
            }
            let began = self.lock().hooks;
            (self.source.read(links).await, began)
        };
        let (read, began) = read;
        if self.source.generation() != Some(generation) {
            Self::fence(&mut self.lock(), self.source.generation());
            return Err(LinkedError::NotConnected);
        }
        match read {
            Ok(work) => self.keep(
                Asked {
                    owner,
                    project,
                    issue,
                    key,
                    links,
                },
                work,
                generation,
                began,
            ),
            Err(SourceError::RateLimited) => {
                let now = self.clock.now_millis();
                let retry_at = {
                    let mut state = self.lock();
                    let next = nessa_issues_core::linked_work::next_rate_limit_until(
                        u64::try_from(state.limited_until).unwrap_or(0),
                        u64::try_from(now).unwrap_or(0),
                    );
                    state.limited_until = i64::try_from(next).unwrap_or(i64::MAX);
                    state.limited_until
                };
                match self.held_answer(&key, links) {
                    Some(held) => Ok(LinkedRead {
                        retry_at: Some(retry_at),
                        ..held
                    }),
                    None => Err(LinkedError::RateLimited { retry_at }),
                }
            }
            Err(SourceError::NotConnected) => {
                Self::fence(&mut self.lock(), None);
                Err(LinkedError::NotConnected)
            }
            Err(SourceError::Unauthorized) => Err(LinkedError::Unauthorized),
            Err(SourceError::Unreachable | SourceError::NotFound) => self
                .held_answer(&key, links)
                .ok_or(LinkedError::Unreachable),
        }
    }

    fn keep(
        &self,
        asked: Asked<'_>,
        work: LinkedWork,
        generation: SignInMark,
        began: u64,
    ) -> Result<LinkedRead, LinkedError> {
        let Asked {
            owner,
            project,
            issue,
            key,
            links,
        } = asked;
        let read_at = self.clock.now_millis();
        let (changed, fresh) = {
            let mut state = self.lock();
            if self.source.generation() != Some(generation) {
                Self::fence(&mut state, self.source.generation());
                return Err(LinkedError::NotConnected);
            }
            let changed = state
                .held
                .get(&key)
                .is_none_or(|held| held.work != work || held.links != links);
            let held = Held {
                owner: owner.clone(),
                project: project.clone(),
                links: links.to_vec(),
                repositories: repositories_of(links, &work),
                work: work.clone(),
                read_at,
                generation,
                mark: began,
            };
            let fresh = !state.marked(&held);
            state.held.insert(key.clone(), held);
            state.order.retain(|known| known != &key);
            state.order.push_back(key);
            while state.order.len() > MAX_HELD {
                if let Some(oldest) = state.order.pop_front() {
                    state.held.remove(&oldest);
                }
            }
            if changed {
                state.record_change(owner, project, issue.clone());
            }
            (changed, fresh)
        };
        if changed {
            self.notifier.changed(owner, project);
        }
        Ok(LinkedRead {
            work,
            read_at,
            fresh,
            retry_at: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{CheckSummary, LinkedIssue, PullRequest, PullState, ReviewState};
    use nessa_auth_ports::domain::{OrganizationId, PrincipalId};
    use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
    use tokio::sync::Notify;

    struct Clock(AtomicI64);
    impl WallClock for Clock {
        fn now_millis(&self) -> i64 {
            self.0.load(Ordering::SeqCst)
        }
    }

    struct Source {
        mark: Mutex<Option<SignInMark>>,
        answers: Mutex<VecDeque<Result<LinkedWork, SourceError>>>,
        reads: AtomicUsize,
        gate: Mutex<Option<Arc<Notify>>>,
    }
    impl LinkedWorkSource for Source {
        fn generation(&self) -> Option<SignInMark> {
            *self.mark.lock().unwrap()
        }
        fn read<'a>(&'a self, _links: &'a [GithubIssueRef]) -> SourceFuture<'a, LinkedWork> {
            Box::pin(async move {
                self.reads.fetch_add(1, Ordering::SeqCst);
                let gate = self.gate.lock().unwrap().clone();
                if let Some(gate) = gate {
                    gate.notified().await;
                }
                self.answers
                    .lock()
                    .unwrap()
                    .pop_front()
                    .unwrap_or(Err(SourceError::Unreachable))
            })
        }
    }

    #[derive(Default)]
    struct Told(AtomicUsize);
    impl LinkedWorkNotifier for Told {
        fn changed(&self, _owner: &Owner, _project: &ProjectId) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }

    fn work(title: &str) -> LinkedWork {
        LinkedWork {
            issues: vec![LinkedIssue {
                reference: GithubIssueRef::parse("nessalabs/nessa-agent#7").unwrap(),
                title: title.into(),
                closed: false,
            }],
            ..LinkedWork::default()
        }
    }

    struct World {
        reads: Arc<LinkedWorkReads>,
        source: Arc<Source>,
        clock: Arc<Clock>,
        told: Arc<Told>,
        owner: Owner,
        project: ProjectId,
        issue: IssueId,
        links: Vec<GithubIssueRef>,
    }

    fn world(answers: Vec<Result<LinkedWork, SourceError>>) -> World {
        let source = Arc::new(Source {
            mark: Mutex::new(Some((1, 9))),
            answers: Mutex::new(answers.into()),
            reads: AtomicUsize::new(0),
            gate: Mutex::new(None),
        });
        let clock = Arc::new(Clock(AtomicI64::new(1_000_000)));
        let told = Arc::new(Told::default());
        World {
            reads: Arc::new(LinkedWorkReads::new(
                source.clone(),
                clock.clone(),
                told.clone(),
            )),
            source,
            clock,
            told,
            owner: Owner::person(
                OrganizationId::new("org".to_owned()).unwrap(),
                PrincipalId::new("person".to_owned()).unwrap(),
            ),
            project: ProjectId::new("default").unwrap(),
            issue: IssueId::new("issue-1").unwrap(),
            links: vec![GithubIssueRef::parse("nessalabs/nessa-agent#7").unwrap()],
        }
    }

    impl World {
        async fn read(&self, refresh: Refresh) -> Result<LinkedRead, LinkedError> {
            self.reads
                .read(
                    &self.owner,
                    &self.project,
                    &self.issue,
                    &self.links,
                    refresh,
                )
                .await
        }
        fn later(&self, ms: i64) {
            self.clock.0.fetch_add(ms, Ordering::SeqCst);
        }
        fn fetched(&self) -> usize {
            self.source.reads.load(Ordering::SeqCst)
        }
    }

    #[tokio::test]
    async fn a_fresh_read_is_answered_without_asking_github_again() {
        let w = world(vec![Ok(work("a")), Ok(work("b"))]);
        let first = w.read(Refresh::Cached).await.unwrap();
        assert!(first.fresh);
        w.later(FRESH_MS - 1);
        assert_eq!(w.read(Refresh::Cached).await.unwrap(), first);
        assert_eq!(w.fetched(), 1);
        w.later(1);
        let again = w.read(Refresh::Cached).await.unwrap();
        assert_eq!(again.work, work("b"));
        assert_eq!(w.fetched(), 2);
        assert_eq!(w.told.0.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn refresh_now_reads_again_only_past_the_floor() {
        let w = world(vec![Ok(work("a")), Ok(work("a"))]);
        w.read(Refresh::Cached).await.unwrap();
        w.later(REFRESH_FLOOR_MS - 1);
        w.read(Refresh::Now).await.unwrap();
        assert_eq!(w.fetched(), 1);
        w.later(1);
        w.read(Refresh::Now).await.unwrap();
        assert_eq!(w.fetched(), 2);
        assert_eq!(
            w.told.0.load(Ordering::SeqCst),
            1,
            "the same read tells no one"
        );
    }

    #[tokio::test]
    async fn asks_that_arrive_during_a_fetch_share_it() {
        let w = world(vec![Ok(work("a")), Ok(work("b"))]);
        let gate = Arc::new(Notify::new());
        *w.source.gate.lock().unwrap() = Some(gate.clone());
        let w = Arc::new(w);
        let asks: Vec<_> = (0..5)
            .map(|_| {
                let w = w.clone();
                tokio::spawn(async move { w.read(Refresh::Cached).await })
            })
            .collect();
        while w.fetched() == 0 {
            tokio::task::yield_now().await;
        }
        for _ in 0..20 {
            tokio::task::yield_now().await;
        }
        gate.notify_one();
        for ask in asks {
            assert_eq!(ask.await.unwrap().unwrap().work, work("a"));
        }
        assert_eq!(w.fetched(), 1);
    }

    #[tokio::test]
    async fn a_read_made_under_another_sign_in_is_dropped() {
        let w = world(vec![Ok(work("a")), Ok(work("b"))]);
        w.read(Refresh::Cached).await.unwrap();
        *w.source.mark.lock().unwrap() = Some((1, 10));
        assert_eq!(w.read(Refresh::Cached).await.unwrap().work, work("b"));
        *w.source.mark.lock().unwrap() = None;
        assert_eq!(
            w.read(Refresh::Cached).await,
            Err(LinkedError::NotConnected)
        );
        *w.source.mark.lock().unwrap() = Some((1, 10));
        assert_eq!(
            w.read(Refresh::Cached).await,
            Err(LinkedError::Unreachable),
            "nothing from before the sign-out is shown"
        );
    }

    #[tokio::test]
    async fn a_fetch_that_lands_after_the_sign_in_changed_is_thrown_away() {
        let w = Arc::new(world(vec![Ok(work("a"))]));
        let gate = Arc::new(Notify::new());
        *w.source.gate.lock().unwrap() = Some(gate.clone());
        let ask = {
            let w = w.clone();
            tokio::spawn(async move { w.read(Refresh::Cached).await })
        };
        while w.fetched() == 0 {
            tokio::task::yield_now().await;
        }
        *w.source.mark.lock().unwrap() = Some((2, 9));
        gate.notify_one();
        assert_eq!(ask.await.unwrap(), Err(LinkedError::NotConnected));
        assert_eq!(w.told.0.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn a_failed_fetch_across_a_new_sign_in_shows_nothing_from_the_old_one() {
        let w = Arc::new(world(vec![Ok(work("a")), Err(SourceError::Unreachable)]));
        w.read(Refresh::Cached).await.unwrap();
        w.later(FRESH_MS);
        let gate = Arc::new(Notify::new());
        *w.source.gate.lock().unwrap() = Some(gate.clone());
        let ask = {
            let w = w.clone();
            tokio::spawn(async move { w.read(Refresh::Cached).await })
        };
        while w.fetched() == 1 {
            tokio::task::yield_now().await;
        }
        *w.source.mark.lock().unwrap() = Some((2, 9));
        gate.notify_one();
        assert_eq!(ask.await.unwrap(), Err(LinkedError::NotConnected));
    }

    #[tokio::test]
    async fn a_read_that_waited_while_the_sign_in_changed_answers_nothing_held() {
        let w = world(vec![Ok(work("a"))]);
        w.read(Refresh::Cached).await.unwrap();
        *w.source.mark.lock().unwrap() = Some((2, 9));
        let waited = w
            .reads
            .look(&key(&w.owner, &w.issue), &w.links, Refresh::Cached, (1, 9));
        assert!(matches!(waited, Look::SignedOut));
        assert!(w.reads.lock().held.is_empty());
    }

    #[tokio::test]
    async fn reads_waiting_for_a_fetch_slot_respect_a_rate_limit_set_meanwhile() {
        let w = Arc::new(world(vec![
            Err(SourceError::RateLimited),
            Ok(work("b")),
            Ok(work("c")),
            Ok(work("d")),
        ]));
        let gate = Arc::new(Notify::new());
        *w.source.gate.lock().unwrap() = Some(gate.clone());
        let ask = |name: &'static str| {
            let w = w.clone();
            tokio::spawn(async move {
                w.reads
                    .read(
                        &w.owner,
                        &w.project,
                        &IssueId::new(name).unwrap(),
                        &w.links,
                        Refresh::Cached,
                    )
                    .await
            })
        };
        let running: Vec<_> = ["i1", "i2", "i3", "i4"].into_iter().map(ask).collect();
        while w.fetched() < 4 {
            tokio::task::yield_now().await;
        }
        let waiting = ask("i5");
        for _ in 0..50 {
            tokio::task::yield_now().await;
        }
        gate.notify_one();
        let retry_at = 1_000_000 + RATE_LIMIT_PAUSE_MS;
        let first = running.into_iter().next().unwrap();
        let waited = tokio::time::timeout(std::time::Duration::from_secs(5), waiting)
            .await
            .expect("the waiting read asked GitHub during the pause");
        assert!(matches!(
            waited.unwrap(),
            Err(LinkedError::RateLimited { retry_at: at }) if at == retry_at
        ));
        assert_eq!(w.fetched(), 4);
        for _ in 0..3 {
            gate.notify_one();
        }
        let _ = first.await;
    }

    #[tokio::test]
    async fn the_rate_limit_holds_reads_back_and_keeps_what_is_held() {
        let w = world(vec![Err(SourceError::RateLimited), Ok(work("a"))]);
        let refused = w.read(Refresh::Cached).await;
        let retry_at = 1_000_000 + RATE_LIMIT_PAUSE_MS;
        assert_eq!(refused, Err(LinkedError::RateLimited { retry_at }));
        w.later(RATE_LIMIT_PAUSE_MS - 1);
        assert_eq!(
            w.read(Refresh::Now).await,
            Err(LinkedError::RateLimited { retry_at })
        );
        assert_eq!(w.fetched(), 1);
        w.later(1);
        assert!(w.read(Refresh::Cached).await.unwrap().fresh);
        w.source
            .answers
            .lock()
            .unwrap()
            .push_back(Err(SourceError::RateLimited));
        w.later(FRESH_MS);
        let held = w.read(Refresh::Cached).await.unwrap();
        assert!(!held.fresh);
        assert_eq!(held.work, work("a"));
        assert!(held.retry_at.is_some());
    }

    #[tokio::test]
    async fn an_unreachable_github_keeps_the_held_read_as_not_fresh() {
        let w = world(vec![Ok(work("a")), Err(SourceError::Unreachable)]);
        w.read(Refresh::Cached).await.unwrap();
        w.later(FRESH_MS);
        let held = w.read(Refresh::Cached).await.unwrap();
        assert!(!held.fresh);
        assert_eq!(held.retry_at, None);
    }

    #[tokio::test]
    async fn open_feeds_learn_which_issues_changed() {
        let w = world(vec![Ok(work("a")), Ok(work("b"))]);
        let newest = |project| w.reads.newest_changes(&w.owner, project);
        assert_eq!(newest(&w.project), vec![]);
        w.read(Refresh::Cached).await.unwrap();
        let first = newest(&w.project);
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].0, w.issue);
        w.later(FRESH_MS);
        w.read(Refresh::Cached).await.unwrap();
        let second = newest(&w.project);
        assert_eq!(second.len(), 1, "each issue once");
        assert!(second[0].1 > first[0].1, "another mark for another change");
        assert_eq!(newest(&ProjectId::new("other").unwrap()), vec![]);
    }

    #[tokio::test]
    async fn one_webhook_marks_every_issue_it_changed() {
        let w = world((0..MAX_HELD).map(|_| Ok(work("a"))).collect());
        for n in 0..MAX_HELD {
            let issue = IssueId::new(&format!("i{n}")).unwrap();
            let read = w
                .reads
                .read(&w.owner, &w.project, &issue, &w.links, Refresh::Cached);
            read.await.unwrap();
        }
        let before: HashMap<_, _> = w
            .reads
            .newest_changes(&w.owner, &w.project)
            .into_iter()
            .collect();
        assert_eq!(before.len(), MAX_HELD);
        w.reads.github_event("nessalabs", "nessa-agent");
        let after: HashMap<_, _> = w
            .reads
            .newest_changes(&w.owner, &w.project)
            .into_iter()
            .collect();
        assert_eq!(after.len(), MAX_HELD);
        assert!(after.iter().all(|(issue, mark)| *mark > before[issue]));
    }

    #[tokio::test]
    async fn a_webhook_makes_the_held_read_stale_and_tells_the_feed_once() {
        let w = world(vec![Ok(work("a")), Ok(work("b"))]);
        w.read(Refresh::Cached).await.unwrap();
        assert_eq!(w.told.0.load(Ordering::SeqCst), 1);
        let before = w.reads.newest_changes(&w.owner, &w.project);
        w.reads.github_event("other", "repo");
        assert_eq!(w.read(Refresh::Cached).await.unwrap().work, work("a"));
        assert_eq!(
            w.fetched(),
            1,
            "another repository's webhook changes nothing"
        );
        w.reads.github_event("NessaLabs", "Nessa-Agent");
        w.reads.github_event("nessalabs", "nessa-agent");
        assert_eq!(
            w.told.0.load(Ordering::SeqCst),
            2,
            "told once, not per webhook"
        );
        assert_ne!(w.reads.newest_changes(&w.owner, &w.project), before);
        assert_eq!(w.fetched(), 1, "a webhook reads nothing");
        assert_eq!(w.read(Refresh::Cached).await.unwrap().work, work("b"));
        assert_eq!(w.fetched(), 2);
        assert_eq!(w.read(Refresh::Cached).await.unwrap().work, work("b"));
        assert_eq!(w.fetched(), 2, "the new read is fresh again");
    }

    #[tokio::test]
    async fn a_fetch_running_when_a_webhook_lands_is_held_but_not_fresh() {
        let w = Arc::new(world(vec![Ok(work("a")), Ok(work("b"))]));
        let gate = Arc::new(Notify::new());
        *w.source.gate.lock().unwrap() = Some(gate.clone());
        let ask = {
            let w = w.clone();
            tokio::spawn(async move { w.read(Refresh::Cached).await })
        };
        while w.fetched() == 0 {
            tokio::task::yield_now().await;
        }
        w.reads.github_event("nessalabs", "nessa-agent");
        gate.notify_one();
        let overtaken = ask.await.unwrap().unwrap();
        assert_eq!(overtaken.work, work("a"));
        assert!(
            !overtaken.fresh,
            "a webhook that overtook the fetch makes its answer stale"
        );
        *w.source.gate.lock().unwrap() = None;
        assert_eq!(w.read(Refresh::Cached).await.unwrap().work, work("b"));
        assert_eq!(w.fetched(), 2);
    }

    #[tokio::test]
    async fn a_webhook_from_a_linked_pull_requests_repository_makes_the_read_stale() {
        let mut across = work("a");
        across.pulls.push(PullRequest {
            reference: GithubIssueRef::parse("other/fork#3").unwrap(),
            title: "Fix it".into(),
            state: PullState::Open,
            commits: 1,
            base: "main".into(),
            merged_by: None,
            conflicts: None,
            reviewers: Vec::new(),
            review: ReviewState::None,
            checks: Vec::new(),
            checks_truncated: false,
            summary: CheckSummary::default(),
        });
        let w = world(vec![Ok(across), Ok(work("b"))]);
        w.read(Refresh::Cached).await.unwrap();
        let before = w.told.0.load(Ordering::SeqCst);
        w.reads.github_event("Other", "Fork");
        assert_eq!(w.told.0.load(Ordering::SeqCst), before + 1);
        assert_eq!(w.read(Refresh::Cached).await.unwrap().work, work("b"));
        assert_eq!(w.fetched(), 2);
    }

    #[tokio::test]
    async fn forgetting_old_marks_never_makes_a_read_fresh() {
        let w = world(vec![Ok(work("a")), Ok(work("b"))]);
        w.read(Refresh::Cached).await.unwrap();
        w.reads.github_event("nessalabs", "nessa-agent");
        for n in 0..MAX_MARKED_REPOSITORIES {
            w.reads.github_event("other", &format!("repo{n}"));
        }
        assert!(!w.reads.lock().marks.contains_key("nessalabs/nessa-agent"));
        assert_eq!(w.read(Refresh::Cached).await.unwrap().work, work("b"));
    }
}
