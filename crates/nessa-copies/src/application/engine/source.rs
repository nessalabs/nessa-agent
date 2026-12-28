use super::{artifacts_failed, storage_failed, CopyHost};
use crate::application::{CopiesStore, CopySource, OwnedArtifact};
use crate::domain::{SourceProblem, StoreProblem};
use nessa_sync::publishing::application::{ItemSource, SourceUnavailable};
use nessa_sync::publishing::domain::Id;
use std::collections::HashSet;
use std::sync::Arc;

pub struct WantedArtifacts {
    pub source: Arc<dyn CopySource>,
    pub store: Arc<dyn CopiesStore>,
}

fn source_failed(problem: SourceProblem) -> SourceUnavailable {
    if let SourceProblem::Unavailable(detail) = &problem {
        artifacts_failed(detail);
    }
    SourceUnavailable
}

fn store_failed(problem: StoreProblem) -> SourceUnavailable {
    if let StoreProblem::Unavailable(detail) | StoreProblem::Corrupt(detail) = &problem {
        storage_failed(detail);
    }
    SourceUnavailable
}

impl WantedArtifacts {
    async fn left_out(
        &self,
        account: &Id,
        after: Option<&Id>,
        page: &[(Id, u64)],
        most: usize,
    ) -> Result<HashSet<Id>, SourceUnavailable> {
        let Some((last, _)) = page.last() else {
            return Ok(HashSet::new());
        };
        let mut found = HashSet::new();
        let mut after = after.cloned();
        loop {
            let kept = self.store.items(account, after.as_ref(), most).await;
            let kept = kept.map_err(store_failed)?;
            let end = kept.last().map(|one| one.item.id.clone());
            let is_last_page = kept.len() < most;
            let left_out = kept.into_iter().filter(|one| one.left_out);
            found.extend(left_out.map(|one| one.item.id));
            match end {
                Some(end) if !is_last_page && end < *last => after = Some(end),
                _ => return Ok(found),
            }
        }
    }
}

impl ItemSource<CopyHost> for WantedArtifacts {
    async fn change_of(
        &self,
        account: &Id,
        owner: &String,
        item: &Id,
    ) -> Result<Option<u64>, SourceUnavailable> {
        let change = self.source.change_of(owner, item.as_str()).await;
        let Some(change) = change.map_err(source_failed)? else {
            return Ok(None);
        };
        let kept = self.store.item(account, item).await;
        let is_left_out = kept.map_err(store_failed)?.left_out;
        Ok((!is_left_out).then_some(change))
    }

    async fn list(
        &self,
        account: &Id,
        owner: &String,
        after: Option<&Id>,
        most: usize,
    ) -> Result<Vec<(Id, u64)>, SourceUnavailable> {
        let mut wanted = Vec::new();
        let mut after = after.cloned();
        while wanted.len() < most {
            let owned = self
                .source
                .owned(owner, after.as_ref().map(Id::as_str), most);
            let owned = owned.await.map_err(source_failed)?;
            let page: Vec<(Id, u64)> = owned
                .into_iter()
                .map(|OwnedArtifact { artifact, change }| Ok((Id::new(artifact)?, change)))
                .collect::<Result<_, _>>()
                .map_err(|_: nessa_sync::replication::domain::ValidationError| SourceUnavailable)?;
            let left_out = self.left_out(account, after.as_ref(), &page, most).await?;
            let is_last_page = page.len() < most;
            after = page.last().map(|one| one.0.clone());
            wanted.extend(page.into_iter().filter(|one| !left_out.contains(&one.0)));
            if is_last_page {
                break;
            }
        }
        wanted.truncate(most);
        Ok(wanted)
    }
}
