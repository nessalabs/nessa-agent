use super::{super::in_time::in_time, OwnCopies};
use crate::{
    application::FoundDatabase,
    domain::{AwayError, OwnCopy, OwnDatabase, OwnDatabases, SetBack, WhyMissing},
};
use futures_util::StreamExt;
use nessa_databases_core::is_env;
use nessa_databases_talk::NotCopied;
use nessa_timer::clock;
use std::{path::Path, time::Duration};

pub const MOST_DATABASES_COPIED: usize = 20;
pub const LONGEST_FOR_DATABASES: Duration = Duration::from_secs(15);
const AT_ONCE: usize = 4;

const UNKNOWN: OwnDatabases = OwnDatabases {
    found: Vec::new(),
    is_all: false,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotSetBack {
    NoCopy,
    SetupRuns,
    Missing(WhyMissing),
    Failed(AwayError),
}

impl From<AwayError> for NotSetBack {
    fn from(error: AwayError) -> Self {
        Self::Failed(error)
    }
}

impl From<WhyMissing> for NotSetBack {
    fn from(why: WhyMissing) -> Self {
        Self::Missing(why)
    }
}

impl NotSetBack {
    fn why(&self) -> String {
        match self {
            Self::NoCopy => "the chat has no copy of it".into(),
            Self::SetupRuns => "its worktree is still being set up".into(),
            Self::Missing(why) => why.word().into(),
            Self::Failed(error) => error.to_string(),
        }
    }
}

impl OwnDatabase {
    pub fn can_be_set_back(&self) -> bool {
        let name = self.path.rsplit('/').next().unwrap_or(&self.path);
        !is_env(name) && self.missing.is_none_or(WhyMissing::may_pass)
    }
}

impl OwnCopies {
    pub async fn set_back_database(
        &self,
        chat: &str,
        path: &str,
        who: &str,
    ) -> Result<(), NotSetBack> {
        let lock = self.locks.of(chat);
        let _held = lock.lock().await;
        let mut copy = self.made(chat)?.ok_or(NotSetBack::NoCopy)?;
        let named = |one: &OwnDatabase| one.path == path && one.can_be_set_back();
        let found = copy.databases.iter().flat_map(|all| &all.found);
        if !found.into_iter().any(named) {
            return Err(NotSetBack::NoCopy);
        }
        let at_rest = match self.setups.get() {
            Some(setups) => Some(setups.at_rest(chat).await?),
            None => None,
        };
        let done = match at_rest {
            Some(None) => Err(NotSetBack::SetupRuns),
            _ => self.sets_back(&mut copy, path).await,
        };
        let after = match done {
            Ok(()) => format!("database={path}; the project's data"),
            Err(_) => format!("database={path}; not set back"),
        };
        let before = format!("database={path}");
        let moved = (before.as_str(), after.as_str());
        let failure = done.as_ref().err().map(NotSetBack::why);
        self.note(&copy, "database_set_back", moved, "asked", failure, who)?;
        done?;
        Ok(self.says(&mut copy, path, |one| {
            one.missing = None;
            one.set_back = one.set_back.map(|back| SetBack {
                is_over: true,
                ..back
            });
        })?)
    }

    async fn sets_back(&self, copy: &mut OwnCopy, path: &str) -> Result<(), NotSetBack> {
        let folder = copy.folder.clone();
        let room = self.worktrees.makes_room(&folder).await?;
        let done = self.sets_back_from(copy, path, &room).await;
        if let Err(error) = self.worktrees.clears_room(&room).await {
            tracing::warn!(%error, chat = copy.chat, "where a copy was made is not cleared");
        }
        done
    }

    async fn sets_back_from(
        &self,
        copy: &mut OwnCopy,
        path: &str,
        room: &Path,
    ) -> Result<(), NotSetBack> {
        let databases = self.databases.get().ok_or(NotSetBack::NoCopy)?;
        let (trees, folder) = (&self.worktrees, copy.folder.clone());
        let only = [path.to_owned()];
        let there = trees.databases_missing(&copy.project, &folder, &folder, &only);
        let there = there.await?.into_iter().find(|one| one.path == path);
        if let Some(why) = there.as_ref().and_then(|one| one.stays_away) {
            return Err(why.into());
        }
        let made = room.join("0");
        let longest = LONGEST_FOR_DATABASES;
        let copies = databases.copy(&copy.project, path, &made, longest);
        copies.await.map_err(WhyMissing::from)?;

        let before = copy.clone();
        self.says(copy, path, |one| {
            let times = one.set_back.map_or(0, |back| back.times);
            one.set_back = Some(SetBack {
                times: times + 1,
                is_over: false,
            });
        })?;
        let (landed, may_have) = match there {
            Some(_) => {
                let landed = match trees.clears_beside(&folder, path).await {
                    Ok(()) => trees.put_database(&made, &folder, path).await,
                    failed => failed,
                };
                (landed, false)
            }
            None => {
                let puts = databases.put_back(&folder, path, &made, longest).await;
                let is_as_before = matches!(puts, Err(NotCopied::InUse | NotCopied::NoRoom));
                (puts.map_err(WhyMissing::from), !is_as_before)
            }
        };
        if landed.is_err() && !may_have {
            self.records.save(&before)?;
            *copy = before;
        }
        Ok(landed?)
    }

    fn says(
        &self,
        copy: &mut OwnCopy,
        path: &str,
        change: impl Fn(&mut OwnDatabase),
    ) -> Result<(), AwayError> {
        let all = copy.databases.iter_mut().flat_map(|all| &mut all.found);
        all.filter(|one| one.path == path).for_each(change);
        self.records.save(copy)
    }

    pub(super) async fn copy_databases(
        &self,
        copy: &OwnCopy,
        folder: &Path,
        until: Option<clock::Instant>,
        why: (&str, &str),
    ) -> Result<Option<OwnDatabases>, AwayError> {
        let Some(databases) = self.databases.get() else {
            return Ok(None);
        };
        let ends = clock::now() + LONGEST_FOR_DATABASES;
        let ends = until.map_or(ends, |until| until.min(ends));
        let left = || ends.saturating_duration_since(clock::now());
        let (trees, project) = (&self.worktrees, &copy.project);
        let searched = databases.of(project, left() / 2).await;
        let no_search = searched.as_ref().err().map(|why| WhyMissing::from(*why));
        let files = searched.unwrap_or_default();
        let there = trees.databases_missing(project, folder, &copy.folder, &files.paths);
        let there = match in_time(Some(ends), there).await {
            Ok(there) => there,
            Err(error) => {
                tracing::warn!(%error, chat = copy.chat, "a worktree's databases can't be told");
                return Ok(Some(UNKNOWN));
            }
        };
        let mut can_come = 0;
        let is_within = |one: &FoundDatabase| {
            can_come += usize::from(one.stays_away.is_none());
            one.stays_away.is_some() || can_come <= MOST_DATABASES_COPIED
        };
        let there: Vec<_> = there.into_iter().filter(is_within).collect();
        let is_all = files.is_all && can_come <= MOST_DATABASES_COPIED;
        let room = match can_come {
            0 => None,
            _ => Some(trees.makes_room(folder).await),
        };
        let place = &room;
        let there = there.into_iter().enumerate();
        let copied = there.map(|(at, FoundDatabase { path, stays_away })| async move {
            let copies = || async {
                let place = place.as_ref().ok_or(WhyMissing::Failed)?;
                let aside = place.as_ref().map_err(|why| *why)?.join(at.to_string());
                databases.copy(project, &path, &aside, left()).await?;
                trees.put_database(&aside, folder, &path).await
            };
            let missing = match stays_away {
                Some(WhyMissing::NotLookedFor) => no_search.or(stays_away),
                Some(why) => Some(why),
                None => copies().await.err(),
            };
            OwnDatabase {
                path,
                missing,
                set_back: None,
            }
        });
        let found: Vec<_> = futures_util::stream::iter(copied)
            .buffered(AT_ONCE)
            .collect()
            .await;
        let cleared = match &room {
            Some(Ok(room)) => trees.clears_room(room).await,
            _ => Ok(()),
        };
        let noted = found.iter().map(|one| self.note_database(copy, one, why));
        let noted: Vec<_> = noted.collect();
        noted.into_iter().collect::<Result<(), _>>()?;
        cleared?;
        Ok(Some(OwnDatabases { found, is_all }))
    }

    fn note_database(
        &self,
        copy: &OwnCopy,
        database: &OwnDatabase,
        (cause, who): (&str, &str),
    ) -> Result<(), AwayError> {
        let named = format!("database={}", database.path);
        let missing = format!("{named}; missing");
        let (action, after) = match database.missing {
            None => ("database_copied", named.as_str()),
            Some(_) => ("database_not_copied", missing.as_str()),
        };
        let failure = database.missing.map(|why| why.word().to_owned());
        self.note(copy, action, ("none", after), cause, failure, who)
    }
}
