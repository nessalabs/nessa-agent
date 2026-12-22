use super::follower::Copies;
use super::halt::{Halt, Waiting};
use crate::domain::{
    AccountStanding, By, Cause, CloudProblem, CopyNote, CopyRequest, FactsChange, SignedIn,
    StandingChange,
};
use nessa_copies_core::standing::{LastStart, Phase, Standing, StandingStep};

const MOST_SHELF_PAGES: usize = 100;

impl Copies {
    pub(super) async fn standing_of(&self, account: &str) -> Result<AccountStanding, Halt> {
        let standings = self.ports.store.standings().await?;
        Ok(standings
            .into_iter()
            .find(|one| one.account == account)
            .unwrap_or_else(|| AccountStanding::off(account)))
    }

    pub(super) async fn change(
        &self,
        from: &AccountStanding,
        to: Standing,
        facts: FactsChange,
        note: CopyNote,
        request: Option<CopyRequest>,
    ) -> Result<AccountStanding, Halt> {
        let asks_anew =
            matches!(to.start, LastStart::Unanswered { .. }) && to.start != from.standing.start;
        let start_request = if asks_anew {
            self.request_id()?
        } else {
            from.start_request.clone()
        };
        let change = StandingChange {
            to: AccountStanding {
                standing: to,
                start_request,
                ..from.clone()
            },
            facts,
            note,
            request,
        };
        Ok(self.ports.store.change_standing(change).await?)
    }

    pub(super) async fn stand(
        &self,
        signed_in: &SignedIn,
        from: &AccountStanding,
        step: StandingStep,
    ) -> Result<(), Halt> {
        let _turn = self.turn.lock().await;
        let service = &self.ports.service;
        let whole = |problem: CloudProblem| Halt::from(problem).whole_computer();
        let to = match step {
            StandingStep::Rest | StandingStep::BecomeOwed | StandingStep::Follow { .. } => {
                return Ok(())
            }
            StandingStep::Start => {
                let shelf = service
                    .start_copies(signed_in, &from.start_request)
                    .await
                    .map_err(whole)?;
                from.standing.started(shelf.run)
            }
            StandingStep::LearnFromShelf => from.standing.learned(self.open_run(signed_in).await?),
            StandingStep::Stop => {
                if let Some(run) = self.open_run(signed_in).await? {
                    let request = self.request_id()?;
                    match service.stop_copies(signed_in, run, &request).await {
                        Ok(()) | Err(CloudProblem::NotFound) => {}
                        Err(problem) => return Err(whole(problem)),
                    }
                }
                from.standing.stopped()
            }
        };
        let facts = match to.phase {
            Phase::Off => FactsChange::ForgetCopies,
            Phase::On => FactsChange::ForgetWhatTheySay,
            Phase::Starting | Phase::Stopping => FactsChange::Keep,
        };
        let cause = if step == StandingStep::LearnFromShelf && to.phase == Phase::Off {
            Cause::StoppedElsewhere
        } else {
            Cause::CloudAnswered
        };
        self.change(from, to, facts, self.note(By::Gateway, cause), None)
            .await?;
        Ok(())
    }

    pub(super) async fn run_was_refused(
        &self,
        signed_in: &SignedIn,
        from: &AccountStanding,
    ) -> Result<(), Halt> {
        let _turn = self.turn.lock().await;
        let open = self.open_run(signed_in).await?;
        let to = from.standing.refused(open, self.now_ms());
        if to == from.standing {
            return Err(Halt::Again);
        }
        let (facts, cause) = if to.phase == Phase::Off {
            (FactsChange::ForgetCopies, Cause::StoppedElsewhere)
        } else {
            (FactsChange::Keep, Cause::StartedElsewhere)
        };
        self.change(from, to, facts, self.note(By::Gateway, cause), None)
            .await?;
        Ok(())
    }

    pub(super) async fn open_run(&self, signed_in: &SignedIn) -> Result<Option<u64>, Halt> {
        let mut after: Option<String> = None;
        for _ in 0..MOST_SHELF_PAGES {
            let page = self
                .ports
                .service
                .shelves(signed_in, after.as_deref())
                .await
                .map_err(|problem| Halt::from(problem).whole_computer())?;
            let mine = page
                .items
                .iter()
                .find(|one| one.gateway == signed_in.gateway);
            if let Some(shelf) = mine {
                return Ok(Some(shelf.run));
            }
            if page.next.is_none() {
                return Ok(None);
            }
            after = page.next;
        }
        Err(Halt::wait(Waiting::Cloud))
    }
}
