use super::{super::in_time::in_time, OwnCopies};
use crate::{
    application::FoundDatabase,
    domain::{AwayError, OwnCopy, OwnDatabase, OwnDatabases, WhyMissing},
};
use futures_util::StreamExt;
use nessa_timer::clock;
use std::{path::Path, time::Duration};

pub const MOST_DATABASES_COPIED: usize = 20;
pub const LONGEST_FOR_DATABASES: Duration = Duration::from_secs(15);
const AT_ONCE: usize = 4;

const UNKNOWN: OwnDatabases = OwnDatabases {
    found: Vec::new(),
    is_all: false,
};

impl OwnCopies {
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
            OwnDatabase { path, missing }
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
