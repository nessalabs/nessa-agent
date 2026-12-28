use super::leftovers::{self, Leftovers};
use crate::{
    application::{Files, MoveFailure, Opened},
    domain::AwayError,
};
use async_trait::async_trait;
use nessa_away_core::Work;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};
use workspace_sdk::{
    domain::machines::MoveKey,
    moving::{
        Carried, Decision, FileMoveRecords, Folder, IFolder, IMoveRecords, MoveError, Mover,
        Refusal, Secrets, Standing, Why,
    },
};

pub struct Carrier {
    mover: Mover,
    records: Arc<FileMoveRecords>,
}

impl Carrier {
    pub fn new(records: PathBuf) -> Result<Self, AwayError> {
        let records = Arc::new(FileMoveRecords::new(records).map_err(files)?);
        Ok(Self {
            mover: Mover::new(records.clone()).secrets(Secrets::Travel),
            records,
        })
    }
}

fn files(error: impl ToString) -> AwayError {
    AwayError::Files(error.to_string())
}

fn lost_or(error: MoveError) -> AwayError {
    match error {
        MoveError::Lost => AwayError::Lost(error.to_string()),
        error => files(error),
    }
}

fn is_in_the_way(error: &MoveError) -> bool {
    matches!(
        error,
        MoveError::HasWork(_)
            | MoveError::NoSpace { .. }
            | MoveError::Refused(
                Refusal::OwnFile(_) | Refusal::ChangedOnBoth(_) | Refusal::CheckedOutElsewhere(_)
            )
    )
}

fn failure(error: MoveError) -> MoveFailure {
    let why = error.to_string();
    match error {
        MoveError::Changed(_)
        | MoveError::Disturbed(_)
        | MoveError::Decided(_)
        | MoveError::Refused(_)
        | MoveError::MoveEnded
        | MoveError::InvalidInput(_) => MoveFailure::GiveUp(why),
        _ => MoveFailure::AskAgain(why),
    }
}

fn stayed(carried: Carried) -> Vec<String> {
    let told = |why| matches!(why, Why::Worktree | Why::Special);
    let left = carried.left_behind.unwrap_or_default().into_iter();
    left.filter(|left| told(left.why))
        .map(|left| left.path)
        .collect()
}

fn named(key: &str) -> Result<MoveKey, AwayError> {
    MoveKey::new(key).map_err(files)
}

fn at(home: &Path) -> Result<Folder, AwayError> {
    Folder::open(home).map_err(files)
}

fn ask_again(error: AwayError) -> MoveFailure {
    MoveFailure::AskAgain(error.to_string())
}

#[async_trait]
impl Files for Carrier {
    async fn carry_out(
        &self,
        key: &str,
        home: &Path,
        far: &dyn IFolder,
    ) -> Result<Vec<String>, MoveFailure> {
        let moving = named(key).map_err(ask_again)?;
        let home = at(home).map_err(ask_again)?;
        match self.mover.carry(&moving, &home, far).await {
            Ok(carried) => Ok(stayed(carried)),
            Err(error @ MoveError::NoSpace { .. }) => Err(MoveFailure::GiveUp(error.to_string())),
            Err(error) if is_in_the_way(&error) => Err(MoveFailure::Occupied(error.to_string())),
            Err(error) => Err(failure(error)),
        }
    }

    async fn carry_home(
        &self,
        key: &str,
        arrived: &str,
        far: &dyn IFolder,
        home: &Path,
    ) -> Result<Vec<String>, MoveFailure> {
        let moving = named(key).map_err(ask_again)?;
        let arrived = named(arrived).map_err(ask_again)?;
        let root = home;
        let home = at(root).map_err(ask_again)?;
        let carried = match self.mover.carry(&moving, far, &home).await {
            Ok(carried) => carried,
            Err(error) if is_in_the_way(&error) => {
                return Err(MoveFailure::Stuck(error.to_string()))
            }
            Err(error) => return Err(failure(error)),
        };
        let mut told = Vec::new();
        let there = stayed(carried);
        if !there.is_empty() {
            told.push(format!(
                "Stayed on the other machine, and goes with it: {}",
                leftovers::some_of(&there)
            ));
        }
        told.extend(Leftovers::of(root).let_go(&home).await);
        leftovers::let_go_there(far, &[&arrived, &moving]).await;
        Ok(told)
    }

    async fn give_up_out(
        &self,
        key: &str,
        home: &Path,
        far: &dyn IFolder,
    ) -> Result<(), AwayError> {
        let home = at(home)?;
        self.mover
            .give_up(&named(key)?, Some(&home), Some(far))
            .await
            .map_err(lost_or)
    }

    async fn give_up_home(
        &self,
        key: &str,
        far: &dyn IFolder,
        home: &Path,
    ) -> Result<Option<PathBuf>, AwayError> {
        let folder = at(home)?;
        self.mover
            .give_up(&named(key)?, Some(far), Some(&folder))
            .await
            .map_err(lost_or)?;
        Leftovers::of(home).given_up(key).map_err(files)
    }

    async fn open_again(&self, key: &str, was: Work, home: &Path) -> Result<Opened, AwayError> {
        let folder = at(home)?;
        let moving = named(key)?;
        let ended = match was {
            Work::Going => self.mover.give_up(&moving, Some(&folder), None).await,
            Work::Returning => self.mover.give_up(&moving, None, Some(&folder)).await,
            Work::Home | Work::There => Ok(()),
        };
        let came_home = was == Work::Returning && {
            let stands = self.records.decide(&moving, Decision::Returned).await;
            stands.map_err(files)? == Decision::Moved
        };
        match ended {
            Ok(()) | Err(MoveError::Lost | MoveError::Decided(_)) => {}
            Err(error) => return Err(files(error)),
        }
        let leftovers = Leftovers::of(home);
        let standing = folder.standing().await.map_err(files)?;
        let mut told = Vec::new();
        if matches!(standing, Standing::Free | Standing::Away) {
            if let Some(at) = leftovers.given_up(key).map_err(files)? {
                told.push(format!("What was changed here is kept in {}", at.display()));
            }
        }
        match standing {
            Standing::Free => return Ok(Opened { came_home, told }),
            Standing::Away => {}
            standing => {
                return Err(files(format!(
                    "the folder here is still held: {standing:?}"
                )))
            }
        }
        told.extend(leftovers.let_go(&folder).await);
        drop(folder);
        leftovers.clear_ledger(key).map_err(files)?;
        match at(home)?.standing().await.map_err(files)? {
            Standing::Free => Ok(Opened { came_home, told }),
            standing => Err(files(format!("the folder here stays held: {standing:?}"))),
        }
    }
}
