use super::OwnCopies;
use crate::{
    application::{Combined, HeldWork, Merge, Moved},
    domain::{AwayError, OwnCopy, StepKind, WorkStep},
};

const MOST_TRIES: usize = 3;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkStands {
    pub into: String,
    pub can_add: bool,
    pub can_undo: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkDone {
    Done,
    NothingNew,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotDone {
    NoCopy,
    NotWhole(HeldWork),
    Conflict(Vec<String>),
    InTheWay(Vec<String>),
    TargetGone,
    TargetElsewhere,
    TargetAtWork,
    TargetMoves,
    NothingToUndo,
    Failed(AwayError),
}

impl From<AwayError> for NotDone {
    fn from(error: AwayError) -> Self {
        Self::Failed(error)
    }
}

impl NotDone {
    fn why(&self) -> String {
        match self {
            Self::NoCopy => "the chat has no copy of its own".into(),
            Self::NotWhole(held) => held.why().into(),
            Self::Conflict(files) => format!("it can't be combined: {}", files.join(", ")),
            Self::InTheWay(files) => format!("open edits are in the way: {}", files.join(", ")),
            Self::TargetGone => "the branch is gone".into(),
            Self::TargetElsewhere => "another folder is on the branch".into(),
            Self::TargetAtWork => "Git had not finished something in the project's folder".into(),
            Self::TargetMoves => "the branch kept moving".into(),
            Self::NothingToUndo => "nothing was added".into(),
            Self::Failed(error) => error.to_string(),
        }
    }
}

impl OwnCopies {
    pub async fn work(&self, chat: &str) -> Result<Option<WorkStands>, AwayError> {
        let Some(copy) = self.made(chat)? else {
            return Ok(None);
        };
        let mut stands = WorkStands {
            into: copy.from.clone(),
            can_add: false,
            can_undo: false,
        };
        let Some(tip) = self.worktrees.tip(&copy.project, &copy.from).await? else {
            return Ok(Some(stands));
        };
        let last = self.last_landed(&copy, &tip).await?.map(|step| step.kind);
        stands.can_undo = last == Some(StepKind::Add);
        stands.can_add = last == Some(StepKind::Undo) || self.has_new(&copy, &tip).await?;
        Ok(Some(stands))
    }

    pub async fn add_work(&self, chat: &str, who: &str) -> Result<WorkDone, NotDone> {
        let lock = self.locks.of(chat);
        let _held = lock.lock().await;
        let mut copy = self.made(chat)?.ok_or(NotDone::NoCopy)?;
        let _alone = self.alone_in_the_repository(&copy).await;
        let done = match self.save_work(&copy, who).await {
            Ok(()) => self.carry(&mut copy, StepKind::Add, who).await,
            Err(why) => Err(why),
        };
        self.note_refused(&copy, "work_added", &done, who).await?;
        done
    }

    pub async fn undo_work(&self, chat: &str, who: &str) -> Result<WorkDone, NotDone> {
        let lock = self.locks.of(chat);
        let _held = lock.lock().await;
        let mut copy = self.made(chat)?.ok_or(NotDone::NoCopy)?;
        let _alone = self.alone_in_the_repository(&copy).await;
        let done = self.carry(&mut copy, StepKind::Undo, who).await;
        self.note_refused(&copy, "work_undone", &done, who).await?;
        done
    }

    fn made(&self, chat: &str) -> Result<Option<OwnCopy>, AwayError> {
        Ok(self.records.read(chat)?.filter(|copy| copy.is_made))
    }

    async fn alone_in_the_repository(&self, copy: &OwnCopy) -> tokio::sync::OwnedMutexGuard<()> {
        let home = self.worktrees.home(&copy.project, &copy.folder).await;
        let repository = self.repositories.of(&home.to_string_lossy());
        repository.lock_owned().await
    }

    async fn last_landed<'a>(
        &self,
        copy: &'a OwnCopy,
        tip: &str,
    ) -> Result<Option<&'a WorkStep>, AwayError> {
        for step in copy.steps.iter().rev() {
            let trees = &self.worktrees;
            if trees.has_commit(&copy.project, tip, &step.after).await? {
                return Ok(Some(step));
            }
        }
        Ok(None)
    }

    async fn has_new(&self, copy: &OwnCopy, tip: &str) -> Result<bool, AwayError> {
        let work = self.worktrees.head(&copy.folder).await?;
        Ok(!self.worktrees.has_commit(&copy.project, tip, &work).await?
            || self.worktrees.has_open_changes(&copy.folder).await?)
    }

    async fn save_work(&self, copy: &OwnCopy, who: &str) -> Result<(), NotDone> {
        let trees = &self.worktrees;
        if let Some(held) = trees.is_not_whole(&copy.folder).await? {
            return Err(NotDone::NotWhole(held));
        }
        let before = trees.head(&copy.folder).await?;
        let message = format!("Save the work of a Nessa chat\n\nBranch: {}", copy.branch);
        trees.save_open_changes(&copy.folder, &message).await?;
        let after = trees.head(&copy.folder).await?;
        if after != before {
            let moved = (before.as_str(), after.as_str());
            self.note(copy, "work_saved", moved, "it is added", None, who)?;
        }
        Ok(())
    }

    async fn carry(
        &self,
        copy: &mut OwnCopy,
        kind: StepKind,
        who: &str,
    ) -> Result<WorkDone, NotDone> {
        for _ in 0..MOST_TRIES {
            let tip = self.worktrees.tip(&copy.project, &copy.from).await?;
            let tip = tip.ok_or(NotDone::TargetGone)?;
            let planned = match kind {
                StepKind::Add => self.plan_add(copy, &tip).await?,
                StepKind::Undo => Some(self.plan_undo(copy, &tip).await?),
            };
            let Some(after) = planned else {
                return Ok(WorkDone::NothingNew);
            };
            if self.land(copy, kind, &tip, &after, who).await? {
                return Ok(WorkDone::Done);
            }
        }
        Err(NotDone::TargetMoves)
    }

    async fn plan_add(&self, copy: &OwnCopy, tip: &str) -> Result<Option<String>, NotDone> {
        let (trees, project) = (&self.worktrees, &copy.project);
        let work = trees.head(&copy.folder).await?;
        let last = self.last_landed(copy, tip).await?;
        let undone = last.filter(|step| step.kind == StepKind::Undo);
        let brought_back = match undone {
            Some(undone) => {
                let tree = self.turned_around(copy, undone, tip).await?;
                let message = "Bring back the work of a Nessa chat";
                Some(trees.commit(project, &tree, &[tip], message).await?)
            }
            None if trees.has_commit(project, tip, &work).await? => return Ok(None),
            None => None,
        };
        let merge = Merge {
            base: None,
            ours: brought_back.as_deref().unwrap_or(tip),
            theirs: &work,
        };
        let tree = tree_of(trees.combine(project, merge).await?)?;
        let message = format!("Add the work of a Nessa chat\n\nBranch: {}", copy.branch);
        let parents = [tip, &work];
        Ok(Some(
            trees.commit(project, &tree, &parents, &message).await?,
        ))
    }

    async fn plan_undo(&self, copy: &OwnCopy, tip: &str) -> Result<String, NotDone> {
        let last = self.last_landed(copy, tip).await?;
        let added = last.filter(|step| step.kind == StepKind::Add);
        let added = added.ok_or(NotDone::NothingToUndo)?;
        let tree = self.turned_around(copy, added, tip).await?;
        let message = format!(
            "Take back the work of a Nessa chat\n\nBranch: {}\nThis takes back {}.",
            copy.branch, added.after
        );
        let trees = &self.worktrees;
        Ok(trees.commit(&copy.project, &tree, &[tip], &message).await?)
    }

    async fn turned_around(
        &self,
        copy: &OwnCopy,
        step: &WorkStep,
        tip: &str,
    ) -> Result<String, NotDone> {
        let merge = Merge {
            base: Some(&step.after),
            ours: tip,
            theirs: &step.before,
        };
        tree_of(self.worktrees.combine(&copy.project, merge).await?)
    }

    async fn land(
        &self,
        copy: &mut OwnCopy,
        kind: StepKind,
        tip: &str,
        after: &str,
        who: &str,
    ) -> Result<bool, NotDone> {
        let known = copy.steps.clone();
        copy.writes_down(WorkStep {
            kind,
            before: tip.to_owned(),
            after: after.to_owned(),
        });
        self.records.save(copy)?;
        let moved = self
            .worktrees
            .move_branch(&copy.project, &copy.from, tip, after)
            .await?;
        if moved == Moved::There {
            let action = match kind {
                StepKind::Add => "work_added",
                StepKind::Undo => "work_undone",
            };
            let moved = (at(copy, tip), at(copy, after));
            self.note(copy, action, (&moved.0, &moved.1), "asked", None, who)?;
            return Ok(true);
        }
        copy.steps = known;
        self.records.save(copy)?;
        match moved {
            Moved::There | Moved::NoLongerFrom => Ok(false),
            Moved::InTheWay(files) => Err(NotDone::InTheWay(files)),
            Moved::OutElsewhere => Err(NotDone::TargetElsewhere),
            Moved::GitAtWork => Err(NotDone::TargetAtWork),
        }
    }

    async fn note_refused(
        &self,
        copy: &OwnCopy,
        action: &'static str,
        done: &Result<WorkDone, NotDone>,
        who: &str,
    ) -> Result<(), AwayError> {
        let Err(why) = done else {
            return Ok(());
        };
        let tip = self.worktrees.tip(&copy.project, &copy.from).await;
        let tip = tip.ok().flatten().unwrap_or_else(|| "none".into());
        let stays = at(copy, &tip);
        self.note(
            copy,
            action,
            (&stays, &stays),
            "asked",
            Some(why.why()),
            who,
        )
    }
}

fn tree_of(combined: Combined) -> Result<String, NotDone> {
    match combined {
        Combined::Tree(tree) => Ok(tree),
        Combined::Conflict(files) => Err(NotDone::Conflict(files)),
    }
}

fn at(copy: &OwnCopy, commit: &str) -> String {
    format!("branch={}; commit={commit}", copy.from)
}
