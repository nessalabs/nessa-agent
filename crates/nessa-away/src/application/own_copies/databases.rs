use super::OwnCopies;
use crate::{
    application::FoundDatabase,
    domain::{AwayError, OwnCopy, OwnDatabase, OwnDatabases, WhyMissing},
};
use futures_util::StreamExt;
use nessa_timer::clock;
use std::time::Duration;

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
        until: Option<clock::Instant>,
    ) -> Result<Option<OwnDatabases>, AwayError> {
        let Some(databases) = self.databases.get() else {
            return Ok(None);
        };
        let ends = clock::now() + LONGEST_FOR_DATABASES;
        let ends = until.map_or(ends, |until| until.min(ends));
        let left = || ends.saturating_duration_since(clock::now());
        let (trees, project, folder) = (&self.worktrees, &copy.project, &copy.folder);
        let Ok(files) = databases.of(project, left()).await else {
            return Ok(Some(UNKNOWN));
        };
        let there = trees.databases_missing(folder, &files.paths).await?;
        let is_all = files.is_all && there.len() <= MOST_DATABASES_COPIED;
        let there = there.into_iter().take(MOST_DATABASES_COPIED).enumerate();
        let copied = there.map(|(at, FoundDatabase { path, is_ignored })| async move {
            let missing = match is_ignored {
                false => Some(WhyMissing::NotIgnored),
                true => {
                    let aside = trees.beside(folder, at).await?;
                    let made = databases.copy(project, &path, &aside, left()).await;
                    match made {
                        Ok(()) => trees.put_database(&aside, folder, &path).await.err(),
                        Err(why) => Some(why.into()),
                    }
                }
            };
            Ok(OwnDatabase { path, missing })
        });
        let found: Vec<_> = futures_util::stream::iter(copied)
            .buffered(AT_ONCE)
            .collect()
            .await;
        let found: Vec<OwnDatabase> = found.into_iter().collect::<Result<_, AwayError>>()?;
        trees.clear_beside(folder).await?;
        for database in &found {
            self.note_database(copy, database)?;
        }
        Ok(Some(OwnDatabases { found, is_all }))
    }

    fn note_database(&self, copy: &OwnCopy, database: &OwnDatabase) -> Result<(), AwayError> {
        let named = format!("database={}", database.path);
        let missing = format!("{named}; missing");
        let (action, after) = match database.missing {
            None => ("database_copied", named.as_str()),
            Some(_) => ("database_not_copied", missing.as_str()),
        };
        let failure = database.missing.map(|why| why.word().to_owned());
        let cause = "the chat's worktree was made";
        self.note(copy, action, ("none", after), cause, failure, &copy.made_by)
    }
}
