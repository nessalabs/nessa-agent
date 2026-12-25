use super::{asked_text, shelf::place_of, storage_failed, why_text, CopyHost};
use crate::application::{ChangeProblem, CopiesStore};
use crate::domain::{self as copies, ByPerson, Item, Standing};
use nessa_sync::publishing::application::{
    Asked, Cause, Changed, Facts, Place, PublisherStore, Refused, StoreProblem,
};
use nessa_sync::publishing::domain::Id;
use std::sync::Arc;

pub struct KeptCopies(pub Arc<dyn CopiesStore>);

fn failed(problem: copies::StoreProblem) -> StoreProblem {
    match problem {
        copies::StoreProblem::Moved => StoreProblem::Moved,
        copies::StoreProblem::RequestReused => StoreProblem::RequestReused,
        copies::StoreProblem::Unavailable(detail) | copies::StoreProblem::Corrupt(detail) => {
            storage_failed(&detail);
            StoreProblem::Unavailable
        }
    }
}

pub fn asked_what(asked: &Asked<ByPerson>) -> String {
    format!("{} {}", asked.account.as_str(), asked_text(asked.what))
}

impl PublisherStore<CopyHost> for KeptCopies {
    async fn standings(&self) -> Result<Vec<Standing>, StoreProblem> {
        let all = self.0.standings().await.map_err(failed)?;
        Ok(all.into_iter().map(|one| one.standing).collect())
    }

    async fn change_standing(
        &self,
        change: Changed<Standing, ByPerson>,
        facts: Facts,
    ) -> Result<u64, StoreProblem> {
        self.0.change_standing(change, facts).await.map_err(failed)
    }

    async fn was_asked(&self, asked: &Asked<ByPerson>) -> Result<bool, StoreProblem> {
        if !asked.by.may_ask_for(asked.account.as_str()) {
            return Err(StoreProblem::Unavailable);
        }
        let what = asked_what(asked);
        let was = self.0.was_asked(&asked.by, asked.request.as_str(), &what);
        was.await.map_err(failed)
    }

    async fn item(&self, account: &Id, item: &Id) -> Result<Item, StoreProblem> {
        Ok(self.0.item(account, item).await.map_err(failed)?.item)
    }

    async fn items(
        &self,
        account: &Id,
        after: Option<&Id>,
        most: usize,
    ) -> Result<Vec<Item>, StoreProblem> {
        let kept = self.0.items(account, after, most).await.map_err(failed)?;
        Ok(kept.into_iter().map(|one| one.item).collect())
    }

    async fn write_item(
        &self,
        account: &Id,
        run: u64,
        change: Changed<Item, ByPerson>,
    ) -> Result<u64, StoreProblem> {
        let refused = change.record.as_ref().and_then(|one| match one.cause {
            Cause::Refused(why) => Some(why_text(why)),
            _ => None,
        });
        let artifact = change.to.id.clone();
        let written = self.0.write_item(account, run, change).await;
        if let (Some(cause), Err(unwritten)) = (refused, &written) {
            let artifact = artifact.as_str();
            tracing::warn!(
                ?unwritten,
                cause,
                artifact,
                "cloud copies: a failure was not recorded"
            );
        }
        written.map_err(failed)
    }

    async fn refused(&self, refused: Refused<ByPerson>) -> Result<(), StoreProblem> {
        let (by, asked) = refused.asked.unzip();
        let now = refused.account.map(|account| account.as_str().to_owned());
        let admitted = by.as_ref().and_then(|by: &ByPerson| by.account.clone());
        let is_another = admitted.is_some() && now.is_some() && admitted != now;
        let cause = match by {
            Some(_) if is_another => ChangeProblem::NotConnected.cause(),
            Some(_) => ChangeProblem::from(refused.why).cause(),
            None => why_text(refused.why),
        };
        let refused = copies::Refused {
            account: admitted.or(now),
            artifact: None,
            asked: asked.map(asked_text),
            by,
            cause,
            at_ms: refused.at_ms,
        };
        let (asked, account) = (refused.asked, refused.account.clone());
        let written = self.0.refused(refused).await;
        if let Err(unwritten) = &written {
            tracing::warn!(
                ?unwritten,
                cause,
                asked,
                account,
                "cloud copies: a refusal was not recorded"
            );
        }
        written.map_err(failed)
    }

    async fn saw(&self, place: &Place, revision: u64) -> Result<bool, StoreProblem> {
        let saw = self.0.saw(&place_of(place), revision).await;
        saw.map_err(failed)
    }

    async fn seen(
        &self,
        account: &Id,
        device: &Id,
        items: &[Id],
    ) -> Result<Vec<(Id, u64)>, StoreProblem> {
        self.0.seen(account, device, items).await.map_err(failed)
    }
}
