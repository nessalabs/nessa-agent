use super::follower::Copies;
use super::halt::Halt;
use crate::domain::{CloudProblem, Item, SignedIn};

impl Copies {
    pub(super) async fn remove(
        &self,
        signed_in: &SignedIn,
        run: u64,
        item: &Item,
    ) -> Result<(), Halt> {
        let place = Self::place(signed_in, &item.artifact);
        let service = &self.ports.service;
        let leaving = Item {
            fact: item.fact.before_removing(),
            ..item.clone()
        };
        self.keep(&signed_in.account, run, &leaving).await?;
        service
            .start_copy(signed_in, &place, run, &self.request_id()?)
            .await?;
        if let Some(copy) = service.copy(signed_in, &place).await? {
            let request = self.request_id()?;
            match service
                .remove_copy(signed_in, &place, copy.revision, &request)
                .await
            {
                Ok(()) | Err(CloudProblem::NotFound) => {}
                Err(problem) => return Err(problem.into()),
            }
        }
        if let Some(key) = &leaving.key {
            self.ports.remove_key(&signed_in.account, key).await?;
        }
        let gone = Item {
            key: None,
            fact: leaving.fact.removed(),
            ..leaving
        };
        self.keep(&signed_in.account, run, &gone).await
    }
}
