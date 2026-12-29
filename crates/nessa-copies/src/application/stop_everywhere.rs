use nessa_cloud_contract::CopyShelf;
use nessa_cloud_sealing::random_id;

use super::{Copies, LockProblem, SignedIn};
use crate::domain::CloudProblem;

const MOST_PASSES: usize = 5;
const MOST_LISTS: usize = 500;

impl Copies {
    pub async fn stop_everywhere(&self, account: &str) -> Result<(), LockProblem> {
        let signed_in = self.now_signed_in().await?;
        if signed_in.account != account {
            return Err(LockProblem::NotSignedIn);
        }
        for _ in 0..MOST_PASSES {
            let shelves = self.every_shelf(&signed_in).await?;
            if shelves.is_empty() {
                *self.listed() = None;
                self.look_now();
                return Ok(());
            }
            for shelf in shelves {
                self.stop_shelf(&signed_in, &shelf).await?;
            }
        }
        Err(LockProblem::TryLater)
    }

    async fn stop_shelf(&self, signed_in: &SignedIn, shelf: &CopyShelf) -> Result<(), LockProblem> {
        let request = random_id(self.ports.entropy.as_ref(), "request_")
            .map_err(|_| LockProblem::TryLater)?;
        let service = &self.ports.service;
        let stopped = service.stop_copies(signed_in, &shelf.gateway, shelf.run, &request);
        match stopped.await {
            Ok(()) | Err(CloudProblem::Changed | CloudProblem::NotFound) => Ok(()),
            Err(problem) => Err(problem.into()),
        }
    }

    async fn every_shelf(&self, signed_in: &SignedIn) -> Result<Vec<CopyShelf>, LockProblem> {
        let (mut shelves, mut after) = (Vec::new(), None::<String>);
        for _ in 0..MOST_LISTS {
            let page = self.ports.service.shelves(signed_in, after.as_deref());
            let page = page.await?;
            shelves.extend(page.items);
            match page.next {
                Some(next) => after = Some(next),
                None => return Ok(shelves),
            }
        }
        Err(LockProblem::TryLater)
    }
}
