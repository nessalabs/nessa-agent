use super::{
    work::{By, NotDone, WorkDone},
    OwnCopies,
};
use crate::{
    application::{Combined, HeldWork, Merge, Moved},
    domain::{AwayError, OwnCopy, StepKind, TakenIn},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Press {
    pub who: String,
    pub asked_in: String,
    pub over: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AskedTurn {
    pub asked_in: String,
    pub turn: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CombineAsks {
    pub turn: String,
    pub work: String,
    pub target: String,
    pub into: String,
    pub marked: Vec<String>,
    pub bare: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StillOpen {
    pub asked: AskedTurn,
    pub marked: Vec<String>,
    pub bare: Vec<String>,
    pub needs_press: bool,
}

#[derive(Clone, Copy)]
pub(super) enum Adds<'a> {
    Pressed(&'a Press),
    ByItself { over: &'a str },
}

impl Adds<'_> {
    pub(super) fn who(self, copy: &OwnCopy) -> Option<String> {
        match self {
            Self::Pressed(press) => Some(press.who.clone()),
            Self::ByItself { over } => copy
                .taken_in
                .as_ref()
                .filter(|taken| !taken.needs_press && taken.bare.is_empty() && taken.turn() == over)
                .map(|taken| taken.who.clone()),
        }
    }

    fn over(self) -> Option<String> {
        match self {
            Self::Pressed(press) => press.over.clone(),
            Self::ByItself { over } => Some(over.to_owned()),
        }
    }
}

fn asked(taken: &TakenIn) -> AskedTurn {
    AskedTurn {
        asked_in: taken.asked_in.clone(),
        turn: taken.turn(),
    }
}

impl OwnCopies {
    pub fn asked_to_combine(&self, chat: &str) -> Result<Option<AskedTurn>, AwayError> {
        let copy = self.made(chat)?;
        Ok(copy.and_then(|copy| copy.taken_in.as_ref().map(asked)))
    }

    pub async fn person_wrote(&self, chat: &str, wrote: &AskedTurn) -> Result<(), AwayError> {
        let lock = self.locks.of(chat);
        let _held = lock.lock().await;
        let Some(mut copy) = self.made(chat)? else {
            return Ok(());
        };
        match &mut copy.taken_in {
            Some(taken) if !taken.needs_press && asked(taken) != *wrote => taken.needs_press = true,
            _ => return Ok(()),
        }
        self.records.save(&copy)
    }

    async fn keeps_a_divider(
        &self,
        copy: &OwnCopy,
        taken: &TakenIn,
        work: &str,
    ) -> Result<bool, AwayError> {
        let sides = [taken.work.as_str(), taken.target.as_str()];
        let (trees, folder) = (&self.worktrees, &copy.folder);
        let both = trees.dividers(folder, &taken.commit, sides).await?;
        let now = trees.dividers(folder, work, sides).await?;
        let many = |widths: &[usize], width| widths.iter().filter(|one| **one == width).count();
        Ok(both.marks.iter().any(|width| {
            many(&now.widths, *width) + many(&both.marks, *width) > many(&both.widths, *width)
        }))
    }

    async fn is_over(
        &self,
        copy: &OwnCopy,
        taken: &TakenIn,
        work: &str,
    ) -> Result<bool, AwayError> {
        let (trees, project) = (&self.worktrees, &copy.project);
        if !trees.has_commit(project, work, &taken.target).await? {
            return Ok(true);
        }
        Ok(match trees.tip(project, &copy.from).await? {
            Some(tip) => trees.has_commit(project, &tip, &taken.commit).await?,
            None => false,
        })
    }

    pub(super) async fn still_open(&self, copy: &OwnCopy) -> Result<Option<StillOpen>, AwayError> {
        let Some(taken) = &copy.taken_in else {
            return Ok(None);
        };
        let trees = &self.worktrees;
        if !trees.is_there(&copy.folder).await? {
            return Ok(None);
        }
        let Some(work) = trees.tip(&copy.project, &copy.branch).await? else {
            return Ok(None);
        };
        let sides = [taken.work.as_str(), taken.target.as_str()];
        let marked = trees.marked(&copy.folder, None, sides).await?;
        if marked.is_empty() && self.is_over(copy, taken, &work).await? {
            return Ok(None);
        }
        Ok(Some(StillOpen {
            asked: asked(taken),
            marked,
            bare: taken.bare.clone(),
            needs_press: taken.needs_press,
        }))
    }

    pub(super) async fn before_it_is_added(
        &self,
        copy: &mut OwnCopy,
        adds: Adds<'_>,
    ) -> Result<Option<WorkDone>, NotDone> {
        let Some(mut taken) = copy.taken_in.clone() else {
            return Ok(None);
        };
        let trees = &self.worktrees;
        let work = trees.tip(&copy.project, &copy.branch).await?;
        let work = work.ok_or(NotDone::OnOtherBranch)?;
        let sides = [taken.work.as_str(), taken.target.as_str()];
        let left = trees.marked(&copy.folder, Some(&work), sides).await?;
        if left.is_empty() {
            if self.is_over(copy, &taken, &work).await? {
                copy.taken_in = None;
                self.records.save(copy)?;
                return Ok(matches!(adds, Adds::ByItself { .. }).then_some(WorkDone::NothingNew));
            }
            if adds.over() == Some(taken.turn()) {
                let waits = matches!(adds, Adds::ByItself { .. })
                    && self.keeps_a_divider(copy, &taken, &work).await?;
                return Ok(waits.then_some(WorkDone::NothingNew));
            }
        }
        let Adds::Pressed(press) = adds else {
            return Ok(Some(WorkDone::NothingNew));
        };
        taken.presses += 1;
        taken.who.clone_from(&press.who);
        taken.asked_in.clone_from(&press.asked_in);
        taken.needs_press = false;
        let asks = CombineAsks {
            marked: left,
            ..asks(copy, &taken)
        };
        copy.taken_in = Some(taken);
        self.records.save(copy)?;
        self.note_asked(copy, &asks, &press.who)?;
        Ok(Some(WorkDone::Combines(asks)))
    }

    pub(super) async fn takes_in(
        &self,
        copy: &mut OwnCopy,
        press: &Press,
        (work, target): (&str, &str),
        clash: Vec<String>,
    ) -> Result<WorkDone, NotDone> {
        let trees = &self.worktrees;
        let merge = Merge {
            base: None,
            ours: work,
            theirs: target,
        };
        let (tree, files) = match trees.combine(&copy.project, merge).await? {
            Combined::Conflict { tree, files } => (tree, files),
            Combined::Tree(_) => return Err(NotDone::Conflict(clash)),
        };
        let message = format!(
            "Take in {} to combine it with the work of a Nessa chat\n\nBranch: {}",
            copy.from, copy.branch
        );
        let commit = trees
            .commit(&copy.folder, &tree, &[work, target], &message)
            .await?;
        let marked = trees
            .marked(&copy.folder, Some(&commit), [work, target])
            .await?;
        let bare = files.into_iter().filter(|file| !marked.contains(file));
        let bare = bare.collect();
        let before = copy.taken_in.replace(TakenIn {
            commit: commit.clone(),
            work: work.to_owned(),
            target: target.to_owned(),
            marked,
            bare,
            who: press.who.clone(),
            asked_in: press.asked_in.clone(),
            presses: 1,
            needs_press: false,
        });
        let by = By {
            who: &press.who,
            itself: false,
        };
        let known = self.writes_down(copy, StepKind::TakeIn, (work, &commit), by)?;
        let moved = trees
            .move_branch(&copy.folder, &copy.branch, work, &commit)
            .await?;
        if moved == Moved::There {
            self.notes_down(copy, &commit)
                .map_err(NotDone::Unrecorded)?;
            let asks = copy.taken_in.as_ref().map(|taken| asks(copy, taken));
            let asks = asks.ok_or(NotDone::Conflict(clash))?;
            self.note_asked(copy, &asks, &press.who)?;
            return Ok(WorkDone::Combines(asks));
        }
        copy.taken_in = before;
        self.strikes_out(copy, known)?;
        Err(match moved {
            Moved::InTheWay(_) => NotDone::Conflict(clash),
            _ => NotDone::NotWhole(HeldWork::GitAtWork),
        })
    }

    fn note_asked(&self, copy: &OwnCopy, asks: &CombineAsks, who: &str) -> Result<(), NotDone> {
        let stays = format!("branch={}; commit={}", copy.branch, asks.work);
        let cause = format!("it conflicts; turn={}", asks.turn);
        self.note(copy, "combining_asked", (&stays, &stays), &cause, None, who)
            .map_err(NotDone::Unrecorded)
    }

    pub(super) async fn not_added(
        &self,
        copy: &mut OwnCopy,
        done: &Result<WorkDone, NotDone>,
        by: By<'_>,
    ) -> Result<(), AwayError> {
        if let (true, Some(taken)) = (by.itself, &mut copy.taken_in) {
            taken.needs_press = true;
            self.records.save(copy)?;
        }
        self.note_refused(copy, "work_added", done, by).await
    }
}

fn asks(copy: &OwnCopy, taken: &TakenIn) -> CombineAsks {
    CombineAsks {
        turn: taken.turn(),
        work: taken.work.clone(),
        target: taken.target.clone(),
        into: copy.from.clone(),
        marked: taken.marked.clone(),
        bare: taken.bare.clone(),
    }
}
