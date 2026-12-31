use super::{
    combine::{Adds, CombineAsks, Press, StillOpen},
    OwnCopies,
};
use crate::{
    application::{Combined, HeldWork, Merge, Moved},
    domain::{AwayError, OwnCopy, StepKind, StepState, WorkStep},
};
use nessa_timer::clock;
use std::{path::Path, time::Duration};
use tokio::sync::OwnedMutexGuard;

const MOST_TRIES: usize = 3;
const COMBINED: &str = "both versions are combined";
const MOST_WAIT_FOR_OTHERS: Duration = Duration::from_secs(10);

#[derive(Clone, Copy)]
pub(super) struct By<'a> {
    pub(super) who: &'a str,
    pub(super) itself: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkStands {
    pub into: String,
    pub can_add: bool,
    pub can_undo: bool,
    pub still_open: Option<StillOpen>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkStart {
    pub branch: String,
    pub base: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorkDone {
    Done,
    Combines(CombineAsks),
    NothingNew,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotDone {
    NoCopy,
    NotWhole(HeldWork),
    OnOtherBranch,
    Conflict(Vec<String>),
    InTheWay(Vec<String>),
    TargetGone,
    TargetElsewhere,
    TargetAtWork,
    TargetMoves,
    SetupRuns,
    NothingToUndo,
    Failed(AwayError),
    Unrecorded(AwayError),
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
            Self::OnOtherBranch => "its folder is not on the chat's own branch".into(),
            Self::Conflict(files) => format!("it can't be combined: {}", files.join(", ")),
            Self::InTheWay(files) => format!("open edits are in the way: {}", files.join(", ")),
            Self::TargetGone => "the branch is gone".into(),
            Self::TargetElsewhere => "another folder is on the branch".into(),
            Self::TargetAtWork => "Git had not finished something in the project's folder".into(),
            Self::TargetMoves => "others kept working on the branch".into(),
            Self::SetupRuns => "it is still being set up".into(),
            Self::NothingToUndo => "nothing was added".into(),
            Self::Failed(error) | Self::Unrecorded(error) => error.to_string(),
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
            still_open: None,
        };
        let Some(tip) = self.worktrees.tip(&copy.project, &copy.from).await? else {
            return Ok(Some(stands));
        };
        let last = self.last_landed(&copy, &tip).await?.map(|step| step.kind);
        stands.can_undo = last == Some(StepKind::Add);
        stands.can_add = self.worktrees.is_there(&copy.folder).await?
            && (last == Some(StepKind::Undo) || self.has_new(&copy, &tip).await?);
        stands.still_open = self.still_open(&copy).await?;
        Ok(Some(stands))
    }

    pub async fn start_of_work(&self, chat: &str) -> Result<Option<WorkStart>, AwayError> {
        let Some(copy) = self.made(chat)? else {
            return Ok(None);
        };
        let (trees, project) = (&self.worktrees, &copy.project);
        let Some(tip) = trees.tip(project, &copy.from).await? else {
            return Ok(None);
        };
        if !trees.is_there(&copy.folder).await? {
            return Ok(None);
        }
        let Some(branch) = trees.branch_there(&copy.folder).await? else {
            return Ok(None);
        };
        let Some(work) = trees.tip(project, &branch).await? else {
            return Ok(None);
        };
        let Some(shared) = trees.shared(project, &tip, &work).await? else {
            return Ok(None);
        };
        let taken_out = match self.last_landed(&copy, &tip).await? {
            Some(step) if step.kind == StepKind::Undo => Some((&step.before, &step.after)),
            Some(step) if !self.has_new(&copy, &tip).await? => Some((&step.after, &step.before)),
            _ => None,
        };
        let without = match taken_out {
            Some((base, theirs)) => {
                let merge = Merge {
                    base: Some(base),
                    ours: &shared,
                    theirs,
                };
                Some(trees.combine(project, merge).await?)
            }
            None => None,
        };
        Ok(Some(WorkStart {
            branch: copy.from.clone(),
            base: match without {
                Some(Combined::Tree(tree)) => tree,
                Some(Combined::Conflict { .. }) | None => shared,
            },
        }))
    }

    pub async fn add_work(&self, chat: &str, press: &Press) -> Result<WorkDone, NotDone> {
        self.adds(chat, Adds::Pressed(press)).await
    }

    pub async fn add_combined(&self, chat: &str, over: &str) -> Result<WorkDone, NotDone> {
        self.adds(chat, Adds::ByItself { over }).await
    }

    async fn adds(&self, chat: &str, adds: Adds<'_>) -> Result<WorkDone, NotDone> {
        let lock = self.locks.of(chat);
        let _held = lock.lock().await;
        let mut copy = self.made(chat)?.ok_or(NotDone::NoCopy)?;
        let Some(who) = adds.who(&copy) else {
            return Ok(WorkDone::NothingNew);
        };
        let by = By {
            who: &who,
            itself: matches!(adds, Adds::ByItself { .. }),
        };
        let at_rest = match self.setups.get() {
            Some(setups) => match setups.at_rest(chat).await? {
                Some(at_rest) => Some(at_rest),
                None => {
                    let done = Err(NotDone::SetupRuns);
                    self.not_added(&mut copy, &done, by).await?;
                    return done;
                }
            },
            None => None,
        };
        let alone = self.alone_in_the_repository(&copy).await;
        let done = match alone {
            None => Err(NotDone::TargetMoves),
            Some(_) => match self.save_work(&mut copy, by).await {
                Ok(()) => self.adds_saved(&mut copy, adds, by).await,
                Err(why) => Err(why),
            },
        };
        self.not_added(&mut copy, &done, by).await?;
        drop(at_rest);
        done
    }

    pub async fn undo_work(&self, chat: &str, who: &str) -> Result<WorkDone, NotDone> {
        let by = By { who, itself: false };
        let lock = self.locks.of(chat);
        let _held = lock.lock().await;
        let mut copy = self.made(chat)?.ok_or(NotDone::NoCopy)?;
        let alone = self.alone_in_the_repository(&copy).await;
        let done = match alone {
            None => Err(NotDone::TargetMoves),
            Some(_) => match self.settle(&mut copy).await {
                Ok(()) => self.undoes(&mut copy, by).await,
                Err(why) => Err(why.into()),
            },
        };
        self.note_refused(&copy, "work_undone", &done, by).await?;
        done
    }

    pub(super) fn made(&self, chat: &str) -> Result<Option<OwnCopy>, AwayError> {
        Ok(self.records.read(chat)?.filter(|copy| copy.is_made))
    }

    async fn alone_in_the_repository(&self, copy: &OwnCopy) -> Option<OwnedMutexGuard<()>> {
        let home = self.worktrees.home(&copy.project, &copy.folder).await;
        let repository = self.repositories.of(&home.to_string_lossy());
        clock::timeout(MOST_WAIT_FOR_OTHERS, repository.lock_owned())
            .await
            .ok()
    }

    async fn last_landed<'a>(
        &self,
        copy: &'a OwnCopy,
        tip: &str,
    ) -> Result<Option<&'a WorkStep>, AwayError> {
        let carried = copy.steps.iter();
        let carried = carried.filter(|step| step.kind.is_onto_the_target());
        for step in carried.rev() {
            let trees = &self.worktrees;
            if trees.has_commit(&copy.project, tip, &step.after).await? {
                return Ok(Some(step));
            }
        }
        Ok(None)
    }

    async fn has_new(&self, copy: &OwnCopy, tip: &str) -> Result<bool, AwayError> {
        let trees = &self.worktrees;
        let Some(work) = trees.tip(&copy.project, &copy.branch).await? else {
            return Ok(false);
        };
        Ok(!trees.has_commit(&copy.project, tip, &work).await?
            || trees.has_open_changes(&copy.folder).await?)
    }

    async fn save_work(&self, copy: &mut OwnCopy, by: By<'_>) -> Result<(), NotDone> {
        self.settle(copy).await?;
        let trees = &self.worktrees;
        if let Some(held) = trees.is_not_whole(&copy.folder).await? {
            return Err(NotDone::NotWhole(held));
        }
        if trees.branch_there(&copy.folder).await?.as_ref() != Some(&copy.branch) {
            return Err(NotDone::OnOtherBranch);
        }
        let before = trees.tip(&copy.project, &copy.branch).await?;
        let before = before.ok_or(NotDone::OnOtherBranch)?;
        let Some(tree) = trees.tree_with_open_changes(&copy.folder).await? else {
            return Ok(());
        };
        let message = format!("Save the work of a Nessa chat\n\nBranch: {}", copy.branch);
        let after = trees
            .commit(&copy.folder, &tree, &[&before], &message)
            .await?;
        let known = self.writes_down(copy, StepKind::Save, (&before, &after), by)?;
        let is_saved = trees
            .swap_branch(&copy.project, &copy.branch, &before, &after)
            .await?;
        if !is_saved {
            self.strikes_out(copy, known)?;
            return Err(NotDone::NotWhole(HeldWork::GitAtWork));
        }
        self.notes_down(copy, &after).map_err(NotDone::Unrecorded)
    }

    async fn settle(&self, copy: &mut OwnCopy) -> Result<(), AwayError> {
        let steps = copy.steps.clone();
        for step in steps.iter().filter(|step| step.state == StepState::Landed) {
            self.notes_down(copy, &step.after)?;
        }
        for step in steps.iter().filter(|step| step.state == StepState::Written) {
            let (project, branch) = (&copy.project, copy.branch_of(step.kind));
            let Some(tip) = self.worktrees.tip(project, branch).await? else {
                continue;
            };
            let trees = &self.worktrees;
            if trees.has_commit(project, &tip, &step.after).await? {
                self.notes_down(copy, &step.after)?;
            }
        }
        Ok(())
    }

    pub(super) async fn settle_later(&self, chat: &str) -> Result<(), AwayError> {
        let Some(mut copy) = self.made(chat)? else {
            return Ok(());
        };
        if copy.steps.iter().all(|step| step.state == StepState::Noted) {
            return Ok(());
        }
        let Some(_alone) = self.alone_in_the_repository(&copy).await else {
            return Err(AwayError::AtWork);
        };
        self.settle(&mut copy).await
    }

    pub(super) fn writes_down(
        &self,
        copy: &mut OwnCopy,
        kind: StepKind,
        (before, after): (&str, &str),
        by: By<'_>,
    ) -> Result<Vec<WorkStep>, AwayError> {
        let known = copy.steps.clone();
        copy.writes_down(WorkStep {
            kind,
            before: before.to_owned(),
            after: after.to_owned(),
            who: by.who.to_owned(),
            by_itself: by.itself,
            state: StepState::Written,
        });
        self.records.save(copy)?;
        Ok(known)
    }

    pub(super) fn strikes_out(
        &self,
        copy: &mut OwnCopy,
        known: Vec<WorkStep>,
    ) -> Result<(), AwayError> {
        copy.steps = known;
        self.records.save(copy)
    }

    pub(super) fn notes_down(&self, copy: &mut OwnCopy, after: &str) -> Result<(), AwayError> {
        let step = copy.steps.iter().find(|step| step.after == after);
        let Some(step) = step.cloned() else {
            return Ok(());
        };
        let (action, cause) = match step.kind {
            StepKind::Save => ("work_saved", "it is added"),
            StepKind::TakeIn => ("target_taken_in", "it conflicts"),
            StepKind::Add if step.by_itself => ("work_added", COMBINED),
            StepKind::Add => ("work_added", "asked"),
            StepKind::Undo => ("work_undone", "asked"),
        };
        let branch = copy.branch_of(step.kind);
        let moved = (at(branch, &step.before), at(branch, &step.after));
        let noted = self.note(copy, action, (&moved.0, &moved.1), cause, None, &step.who);
        let state = match noted {
            Ok(()) => StepState::Noted,
            Err(_) => StepState::Landed,
        };
        copy.marks(after, state);
        self.records.save(copy)?;
        noted
    }

    async fn undoes(&self, copy: &mut OwnCopy, by: By<'_>) -> Result<WorkDone, NotDone> {
        for _ in 0..MOST_TRIES {
            let tip = self.worktrees.tip(&copy.project, &copy.from).await?;
            let tip = tip.ok_or(NotDone::TargetGone)?;
            let after = self.plan_undo(copy, &tip).await?;
            if self.land(copy, StepKind::Undo, &tip, &after, by).await? {
                return Ok(WorkDone::Done);
            }
        }
        Err(NotDone::TargetMoves)
    }

    async fn adds_saved(
        &self,
        copy: &mut OwnCopy,
        adds: Adds<'_>,
        by: By<'_>,
    ) -> Result<WorkDone, NotDone> {
        if let Some(waits) = self.before_it_is_added(copy, adds).await? {
            return Ok(waits);
        }
        for _ in 0..MOST_TRIES {
            let tip = self.worktrees.tip(&copy.project, &copy.from).await?;
            let tip = tip.ok_or(NotDone::TargetGone)?;
            let after = match self.plan_add(copy, &tip).await? {
                Planned::NothingNew => return Ok(WorkDone::NothingNew),
                Planned::Clash {
                    work,
                    target,
                    files,
                } => match adds {
                    Adds::Pressed(press) => {
                        let sides = (work.as_str(), target.as_str());
                        return self.takes_in(copy, press, sides, files).await;
                    }
                    Adds::ByItself { .. } => return Err(NotDone::Conflict(files)),
                },
                Planned::Lands(after) => after,
            };
            if self.land(copy, StepKind::Add, &tip, &after, by).await? {
                return Ok(WorkDone::Done);
            }
        }
        Err(NotDone::TargetMoves)
    }

    async fn plan_add(&self, copy: &OwnCopy, tip: &str) -> Result<Planned, NotDone> {
        let (trees, project) = (&self.worktrees, &copy.project);
        let work = trees.tip(project, &copy.branch).await?;
        let work = work.ok_or(NotDone::OnOtherBranch)?;
        let last = self.last_landed(copy, tip).await?;
        let undone = last.filter(|step| step.kind == StepKind::Undo);
        let undone = match (undone, &copy.taken_in) {
            (Some(undone), Some(taken))
                if trees
                    .has_commit(project, &taken.target, &undone.after)
                    .await? =>
            {
                None
            }
            (undone, _) => undone,
        };
        let brought_back = match undone {
            Some(undone) => {
                let tree = self.turned_around(copy, undone, tip).await?;
                let message = "Bring back the work of a Nessa chat";
                Some(trees.commit(project, &tree, &[tip], message).await?)
            }
            None if trees.has_commit(project, tip, &work).await? => return Ok(Planned::NothingNew),
            None => None,
        };
        let target = brought_back.as_deref().unwrap_or(tip);
        let merge = Merge {
            base: None,
            ours: target,
            theirs: &work,
        };
        let tree = match trees.combine(project, merge).await? {
            Combined::Tree(tree) => tree,
            Combined::Conflict { files, .. } => {
                let target = target.to_owned();
                return Ok(Planned::Clash {
                    work,
                    target,
                    files,
                });
            }
        };
        let message = format!("Add the work of a Nessa chat\n\nBranch: {}", copy.branch);
        let parents = [tip, &work];
        let landed = trees.commit(project, &tree, &parents, &message).await?;
        Ok(Planned::Lands(landed))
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

    async fn where_it_goes<'a>(&self, copy: &'a OwnCopy) -> Result<&'a Path, AwayError> {
        let trees = &self.worktrees;
        if let Some(folder) = &copy.begun_in {
            if trees.is_there(folder).await?
                && trees.branch_there(folder).await?.as_ref() == Some(&copy.from)
            {
                return Ok(folder);
            }
        }
        Ok(&copy.project)
    }

    async fn land(
        &self,
        copy: &mut OwnCopy,
        kind: StepKind,
        tip: &str,
        after: &str,
        by: By<'_>,
    ) -> Result<bool, NotDone> {
        let known = self.writes_down(copy, kind, (tip, after), by)?;
        let there = self.where_it_goes(copy).await?;
        let trees = &self.worktrees;
        let moved = trees.move_branch(there, &copy.from, tip, after).await?;
        if moved == Moved::There {
            self.notes_down(copy, after).map_err(NotDone::Unrecorded)?;
            if kind == StepKind::Add && copy.taken_in.take().is_some() {
                self.records.save(copy).map_err(NotDone::Unrecorded)?;
            }
            return Ok(true);
        }
        self.strikes_out(copy, known)?;
        match moved {
            Moved::There | Moved::NoLongerFrom => Ok(false),
            Moved::InTheWay(files) => Err(NotDone::InTheWay(files)),
            Moved::OutElsewhere => Err(NotDone::TargetElsewhere),
            Moved::GitAtWork => Err(NotDone::TargetAtWork),
        }
    }

    pub(super) async fn note_refused(
        &self,
        copy: &OwnCopy,
        action: &'static str,
        done: &Result<WorkDone, NotDone>,
        by: By<'_>,
    ) -> Result<(), AwayError> {
        let why = match done {
            Ok(_) | Err(NotDone::Unrecorded(_)) => return Ok(()),
            Err(why) => why,
        };
        let tip = self.worktrees.tip(&copy.project, &copy.from).await;
        let tip = tip.ok().flatten().unwrap_or_else(|| "none".into());
        let stays = at(&copy.from, &tip);
        self.note(
            copy,
            action,
            (&stays, &stays),
            if by.itself { COMBINED } else { "asked" },
            Some(why.why()),
            by.who,
        )
    }
}

enum Planned {
    NothingNew,
    Clash {
        work: String,
        target: String,
        files: Vec<String>,
    },
    Lands(String),
}

fn tree_of(combined: Combined) -> Result<String, NotDone> {
    match combined {
        Combined::Tree(tree) => Ok(tree),
        Combined::Conflict { files, .. } => Err(NotDone::Conflict(files)),
    }
}

fn at(branch: &str, commit: &str) -> String {
    format!("branch={branch}; commit={commit}")
}
