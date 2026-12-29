use nessa_cloud_contract::CopyShelf;
use nessa_cloud_sealing::random_id;

use super::{Copies, LockProblem, SignedIn};
use crate::domain::CloudProblem;

const MOST_LISTS: usize = 500;

impl Copies {
    pub async fn open_shelves(&self, account: &str) -> Result<Vec<CopyShelf>, LockProblem> {
        let signed_in = self.signed_in_as(account).await?;
        let (mut shelves, mut after) = (Vec::new(), None::<String>);
        for _ in 0..MOST_LISTS {
            let page = self.ports.service.shelves(&signed_in, after.as_deref());
            let page = page.await?;
            shelves.extend(page.items);
            match page.next {
                Some(next) => after = Some(next),
                None => return Ok(shelves),
            }
        }
        Err(LockProblem::TryLater)
    }

    pub async fn stop_shelf(
        &self,
        account: &str,
        gateway: &str,
        run: u64,
    ) -> Result<(), LockProblem> {
        let signed_in = self.signed_in_as(account).await?;
        let request = random_id(self.ports.entropy.as_ref(), "request_")
            .map_err(|_| LockProblem::TryLater)?;
        let service = &self.ports.service;
        let stopped = service.stop_copies(&signed_in, gateway, run, &request);
        *self.listed() = None;
        match stopped.await {
            Ok(()) | Err(CloudProblem::Changed | CloudProblem::NotFound) => {
                self.look_now();
                Ok(())
            }
            Err(problem) => Err(problem.into()),
        }
    }

    async fn signed_in_as(&self, account: &str) -> Result<SignedIn, LockProblem> {
        let signed_in = self.now_signed_in().await?;
        if signed_in.account == account {
            Ok(signed_in)
        } else {
            Err(LockProblem::NotSignedIn)
        }
    }
}
