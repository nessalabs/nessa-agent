use super::ports::{BaseFacts, Opened};
use super::service::{ChangesError, ChangesRead, ChangesService, ReadyChange};
use super::turns::{OtherChange, TurnChanges};
use crate::domain::{ChangedFile, Listing, NewSide, TurnName, GITLINK_MODE};
use std::path::Path;
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnFacts {
    pub others: Vec<OtherChange>,
    pub is_whole: bool,
}

impl ChangesService {
    pub async fn read_turn(
        &self,
        folder: &Path,
        turns: &TurnChanges,
        name: &TurnName,
    ) -> Result<ChangesRead, ChangesError> {
        let repository = match self.reader.open(folder).await? {
            Opened::FolderMissing => return Ok(ChangesRead::FolderMissing),
            Opened::NotRepository => return Ok(ChangesRead::NotRepository),
            Opened::Repository(repository) => repository,
        };
        let found = turns.turn(&repository, name).await?;
        let Some((kept, others)) = found.and_then(|(turn, others)| Some((turn.kept?, others)))
        else {
            return Ok(ChangesRead::TurnNotKept);
        };
        let changed = turns.between(&repository, &kept.from, &kept.to).await?;
        let facts = BaseFacts {
            base_ref: None,
            base_commit: Some(kept.from.clone()),
            ..self.reader.base(&repository, None).await?
        };
        let files = changed.rows.into_iter().map(|row| ChangedFile {
            new_side: match row.new_blob {
                Some(id) if row.new_mode == GITLINK_MODE => NewSide::Commit(Some(id)),
                Some(id) => NewSide::Blob(id),
                None => NewSide::Absent,
            },
            path: row.path,
            old_path: row.old_path,
            status: row.status,
            additions: row.additions,
            deletions: row.deletions,
            binary: row.binary,
            old_blob: row.old_blob,
            old_mode: row.old_mode,
            new_mode: row.new_mode,
        });
        let is_whole = kept.is_whole && !changed.left_out;
        let listing = Listing::new(
            &[
                Some(repository.root.to_string_lossy().as_ref()),
                Some(name.chat()),
                Some(name.turn()),
                Some(kept.to.as_str()),
            ],
            facts.base_commit.clone(),
            files.collect(),
            !is_whole,
        );
        let ready = Arc::new(ReadyChange {
            root: repository.root,
            repository: facts,
            listing,
            turn: Some(TurnFacts { others, is_whole }),
        });
        self.kept.keep(ready.clone());
        Ok(ChangesRead::Ready(ready))
    }
}
