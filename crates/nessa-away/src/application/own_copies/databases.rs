use super::{super::in_time::in_time, OwnCopies};
use crate::{
    application::FoundDatabase,
    domain::{AwayError, OwnCopy, OwnDatabase, OwnDatabases, SetBack, WhyMissing},
};
use futures_util::StreamExt;
use nessa_databases_core::is_env;
use nessa_databases_talk::{NotCopied, ProjectDatabases};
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
    ThereNow,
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
            Self::ThereNow => "the chat has made one there itself".into(),
            Self::SetupRuns => "its worktree is still being set up".into(),
            Self::Missing(why) => why.word().into(),
            Self::Failed(error) => error.to_string(),
        }
    }
}

impl OwnDatabase {
    pub fn can_be_set_back(&self) -> bool {
        let name = self.path.rsplit('/').next().unwrap_or(&self.path);
        !self.is_on_a_server && !is_env(name) && self.missing.is_none_or(WhyMissing::may_pass)
    }
}

enum Undone {
    AsItWas(NotSetBack),
    NotKnown(NotSetBack),
}

impl<E: Into<NotSetBack>> From<E> for Undone {
    fn from(why: E) -> Self {
        Self::AsItWas(why.into())
    }
}

fn stands(copy: &OwnCopy, path: &str) -> String {
    let all = copy.databases.iter().flat_map(|all| &all.found);
    let how = match all.into_iter().find(|one| one.path == path) {
        None => "no copy".into(),
        Some(OwnDatabase {
            missing: Some(why), ..
        }) => format!("missing, {}", why.word()),
        Some(OwnDatabase {
            set_back: Some(SetBack { times, is_over, .. }),
            ..
        }) => match is_over {
            true => format!("set back {times} times"),
            false => format!("not known whether set back, {times} times"),
        },
        Some(_) => "copied".into(),
    };
    format!("database={path}; {how}")
}

impl OwnCopies {
    pub async fn set_back_database(
        &self,
        chat: &str,
        path: &str,
        may_replace: bool,
        (who, request): (&str, &str),
    ) -> Result<(), NotSetBack> {
        let lock = self.locks.of(chat);
        let _held = lock.lock().await;
        let mut copy = self.made(chat)?.ok_or(NotSetBack::NoCopy)?;
        let before = stands(&copy, path);
        let note = |copy: &OwnCopy, action, after: &str, failure| {
            let after = format!("database={path}; {after}");
            self.note(copy, action, (&before, &after), "asked", failure, who)
        };
        note(&copy, "database_set_back_began", "asked", None)?;
        let done = self.tries(&mut copy, path, (may_replace, request)).await;
        let (after, done) = match done {
            Ok(()) => ("the project's data", Ok(())),
            Err(Undone::AsItWas(why)) => ("as it was", Err(why)),
            Err(Undone::NotKnown(why)) => ("not known whether set back", Err(why)),
        };
        let failure = done.as_ref().err().map(NotSetBack::why);
        note(&copy, "database_set_back", after, failure)?;
        done?;
        Ok(self.says(&mut copy, path, |one| {
            one.missing = None;
            one.set_back = one.set_back.take().map(SetBack::ended);
        })?)
    }

    pub fn set_back_before(
        &self,
        chat: &str,
        path: &str,
        request: &str,
    ) -> Result<Option<Result<(), NotSetBack>>, AwayError> {
        let all = self.of(chat)?.and_then(|copy| copy.databases);
        let mut all = all.into_iter().flat_map(|all| all.found);
        let back = all.find(|one| one.path == path);
        let is_done = back.and_then(|one| one.set_back?.is_done_by(request));
        Ok(is_done.map(|is_done| match is_done {
            true => Ok(()),
            false => Err(WhyMissing::Failed.into()),
        }))
    }

    async fn tries(
        &self,
        copy: &mut OwnCopy,
        path: &str,
        asked: (bool, &str),
    ) -> Result<(), Undone> {
        let _no_setup_starts = match self.setups.get() {
            Some(setups) => {
                let at_rest = setups.at_rest(&copy.chat).await?;
                Some(at_rest.ok_or(NotSetBack::SetupRuns)?)
            }
            None => None,
        };
        let named = |one: &OwnDatabase| one.path == path && one.can_be_set_back();
        let found = copy.databases.iter().flat_map(|all| &all.found);
        if !found.into_iter().any(named) {
            return Err(NotSetBack::NoCopy.into());
        }
        let folder = copy.folder.clone();
        let room = self.worktrees.makes_room(&folder).await?;
        let done = self.sets_back_from(copy, path, asked, &room).await;
        if let Err(error) = self.worktrees.clears_room(&room).await {
            tracing::warn!(%error, chat = copy.chat, "where a copy was made is not cleared");
        }
        done
    }

    async fn sets_back_from(
        &self,
        copy: &mut OwnCopy,
        path: &str,
        (may_replace, request): (bool, &str),
        room: &Path,
    ) -> Result<(), Undone> {
        let databases = self.databases.get().ok_or(NotSetBack::NoCopy)?;
        let (trees, folder) = (&self.worktrees, copy.folder.clone());
        let only = [path.to_owned()];
        let there = trees.databases_missing(&copy.project, &folder, &folder, &only);
        let there = there.await?.into_iter().find(|one| one.path == path);
        if let Some(why) = there.as_ref().and_then(|one| one.stays_away) {
            return Err(why.into());
        }
        if there.is_none() && !may_replace {
            return Err(NotSetBack::ThereNow.into());
        }
        let made = room.join("0");
        let longest = LONGEST_FOR_DATABASES;
        let copies = databases.copy(&copy.project, path, &made, longest);
        copies.await.map_err(WhyMissing::from)?;

        let before = copy.clone();
        self.says(copy, path, |one| {
            one.set_back = Some(SetBack::begun(one.set_back.take(), request));
        })?;
        let landed = match there {
            Some(_) => {
                let puts = trees.put_database(&made, &folder, path).await;
                puts.map_err(Undone::from)
            }
            None => databases
                .put_back(&folder, path, &made, longest)
                .await
                .map_err(|why| match why {
                    NotCopied::NotThere => NotSetBack::NoCopy.into(),
                    NotCopied::InUse | NotCopied::NoRoom | NotCopied::TooLarge => {
                        WhyMissing::from(why).into()
                    }
                    NotCopied::TooSlow
                    | NotCopied::Failed
                    | NotCopied::ServerOff
                    | NotCopied::NotAllowed
                    | NotCopied::NoProgram => Undone::NotKnown(WhyMissing::from(why).into()),
                }),
        };
        if matches!(landed, Err(Undone::AsItWas(_))) {
            self.records.save(&before)?;
            *copy = before;
        }
        landed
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
        let mut all = self
            .copy_files(databases.as_ref(), copy, (folder, ends), why)
            .await?;
        if let Some(servers) = self.servers.get() {
            let copies = servers.copy(self.worktrees.as_ref(), copy, folder, ends, why);
            let (found, is_all) = copies.await?;
            all.found.extend(found);
            all.is_all &= is_all;
        }
        Ok(Some(all))
    }

    async fn copy_files(
        &self,
        databases: &dyn ProjectDatabases,
        copy: &OwnCopy,
        (folder, ends): (&Path, clock::Instant),
        why: (&str, &str),
    ) -> Result<OwnDatabases, AwayError> {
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
                return Ok(UNKNOWN);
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
                is_on_a_server: false,
                name_there: None,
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
        Ok(OwnDatabases { found, is_all })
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
