use crate::application::{
    ChangesFuture, Look, Renames, RepositoryRoot, Tracked, TrackedRow, TurnEnd, TurnKeeper,
    TurnStart, WorktreeKind,
};
use crate::domain::{
    blob_id, ChangedStatus, KeptFiles, KeptTurn, ObjectFormat, ObjectId, RepoPath, TurnCounts,
    TurnName,
};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Mutex, MutexGuard, PoisonError};

type Files = BTreeMap<String, Vec<u8>>;

#[derive(Default)]
struct Held {
    trees: HashMap<ObjectId, Files>,
    turns: BTreeMap<TurnName, KeptTurn>,
}

pub struct PlainTurns {
    files: Box<dyn Fn() -> Files + Send + Sync>,
    held: Mutex<Held>,
}

fn done<'a, T: Send + 'a>(value: T) -> ChangesFuture<'a, T> {
    Box::pin(async move { Ok(value) })
}

impl PlainTurns {
    pub fn of(files: impl Fn() -> Files + Send + Sync + 'static) -> Self {
        Self {
            files: Box::new(files),
            held: Mutex::default(),
        }
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl TurnKeeper for PlainTurns {
    fn look<'a>(&'a self, repository: &'a RepositoryRoot) -> ChangesFuture<'a, Look> {
        let files = (self.files)();
        let tree = blob_id(repository.format, format!("{files:?}").as_bytes());
        self.held().trees.insert(tree.clone(), files);
        done(Look {
            tree,
            is_whole: true,
            skipped: blob_id(repository.format, b""),
            left_out: BTreeSet::new(),
        })
    }

    fn keep_start<'a>(
        &'a self,
        repository: &'a RepositoryRoot,
        turn: &'a TurnName,
        start: TurnStart,
        look: &'a Look,
    ) -> ChangesFuture<'a, ()> {
        let kept = KeptFiles {
            from: look.tree.clone(),
            to: look.tree.clone(),
            everything: None,
            ended: start.started,
            counts: TurnCounts::default(),
            is_whole: look.is_whole,
        };
        let noted = self.note_unkept(repository, turn, start);
        if let Some(turn) = self.held().turns.get_mut(turn) {
            turn.kept = Some(kept);
        }
        noted
    }

    fn keep_end<'a>(
        &'a self,
        _: &'a RepositoryRoot,
        turn: &'a TurnName,
        end: TurnEnd,
        look: &'a Look,
    ) -> ChangesFuture<'a, ()> {
        let mut held = self.held();
        if let Some(from) = held.turns.get(turn).and_then(|turn| turn.kept.clone()) {
            let changed = changed_between(&held, &from.from, &look.tree);
            let counts = TurnCounts {
                files: changed.len() as u64,
                additions: changed.iter().map(|row| row.additions).sum(),
                deletions: changed.iter().map(|row| row.deletions).sum(),
                others: 0,
            };
            if let Some(turn) = held.turns.get_mut(turn) {
                turn.execution = end.execution;
                turn.kept = Some(KeptFiles {
                    to: look.tree.clone(),
                    ended: end.ended,
                    counts,
                    ..from
                });
            }
        }
        drop(held);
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
        self.held().turns.insert(turn.clone(), kept);
        done(())
    }

    fn resume<'a>(&'a self, _: &'a RepositoryRoot, turn: &'a TurnName) -> ChangesFuture<'a, bool> {
        done(self.held().turns.contains_key(turn))
    }

    fn turns<'a>(
        &'a self,
        _: &'a RepositoryRoot,
        chat: Option<&'a str>,
    ) -> ChangesFuture<'a, Vec<KeptTurn>> {
        let mut turns: Vec<KeptTurn> = self.held().turns.values().cloned().collect();
        turns.retain(|turn| chat.is_none_or(|chat| turn.name.chat() == chat));
        turns.sort_by_key(|turn| turn.started);
        done(turns)
    }

    fn between<'a>(
        &'a self,
        _: &'a RepositoryRoot,
        from: &'a ObjectId,
        to: &'a ObjectId,
        _: Renames,
    ) -> ChangesFuture<'a, Tracked> {
        done(Tracked {
            rows: changed_between(&self.held(), from, to),
            ..Tracked::default()
        })
    }

    fn forget<'a>(&'a self, _: &'a RepositoryRoot, turns: &'a [TurnName]) -> ChangesFuture<'a, ()> {
        self.held().turns.retain(|name, _| !turns.contains(name));
        done(())
    }
}

fn changed_between(held: &Held, from: &ObjectId, to: &ObjectId) -> Vec<TrackedRow> {
    let none = BTreeMap::new();
    let before = held.trees.get(from).unwrap_or(&none);
    let after = held.trees.get(to).unwrap_or(&none);
    let paths: BTreeSet<&String> = before.keys().chain(after.keys()).collect();
    let id = |bytes: &Vec<u8>| blob_id(ObjectFormat::Sha1, bytes);
    let lines = |side: Option<&Vec<u8>>| {
        side.map_or(0, |bytes| {
            bytes.iter().filter(|byte| **byte == b'\n').count() as u64
        })
    };
    let changed = paths.into_iter().filter_map(|path| {
        let (old, new) = (before.get(path), after.get(path));
        (old != new).then(|| TrackedRow {
            path: RepoPath::parse(path).expect("a path"),
            old_path: None,
            status: match (old, new) {
                (None, _) => ChangedStatus::Added,
                (_, None) => ChangedStatus::Deleted,
                _ => ChangedStatus::Modified,
            },
            additions: lines(new),
            deletions: lines(old),
            binary: false,
            old_blob: old.map(id),
            new_blob: new.map(id),
            kind: WorktreeKind::File,
            old_mode: old.map_or(0, |_| 0o100_644),
            new_mode: new.map_or(0, |_| 0o100_644),
        })
    });
    changed.collect()
}
