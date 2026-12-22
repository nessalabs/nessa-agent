use super::door::Turn;
use super::follower::Copies;
use super::halt::Halt;
use super::paging::{Pages, MOST_SHELF_PAGES};
use crate::domain::{
    AccountStanding, By, Cause, CloudProblem, CopyNote, CopyRequest, FactsChange, Refused,
    SignedIn, StandingChange,
};
use nessa_copies_core::standing::{LastStart, Phase, Standing, StandingStep};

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
        _turn: &Turn<'_>,
        signed_in: &SignedIn,
        from: &AccountStanding,
        step: StandingStep,
    ) -> Result<(), Halt> {
        if self.standing_of(&from.account).await?.revision != from.revision {
            return Err(Halt::Moved);
        }
        let next = match step {
            StandingStep::Rest | StandingStep::BecomeOwed | StandingStep::Follow { .. } => {
                return Ok(())
            }
            StandingStep::Start => self
                .open_shelf(signed_in, &from.start_request)
                .await
                .map(|run| from.standing.started(run)),
            StandingStep::LearnFromShelf => self
                .open_run(signed_in)
                .await
                .map(|run| from.standing.learned(run)),
            StandingStep::Stop => self
                .stop_shelf(signed_in)
                .await
                .map(|()| from.standing.stopped()),
        };
        let to = match next {
            Ok(to) => to,
            Err(halt) => {
                self.step_failed(from, halt.cause()).await?;
                return Err(halt);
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

    async fn open_shelf(&self, signed_in: &SignedIn, request: &str) -> Result<u64, Halt> {
        let shelf = self.ports.service.start_copies(signed_in, request).await;
        Ok(shelf
            .map_err(|problem| Halt::from(problem).whole_computer())?
            .run)
    }

    async fn stop_shelf(&self, signed_in: &SignedIn) -> Result<(), Halt> {
        let Some(run) = self.open_run(signed_in).await? else {
            return Ok(());
        };
        let request = self.request_id()?;
        let service = &self.ports.service;
        match service.stop_copies(signed_in, run, &request).await {
            Ok(()) | Err(CloudProblem::NotFound) => Ok(()),
            Err(problem) => Err(Halt::from(problem).whole_computer()),
        }
    }

    pub(super) async fn step_failed(
        &self,
        standing: &AccountStanding,
        cause: &'static str,
    ) -> Result<(), Halt> {
        let failed = (standing.account.clone(), standing.revision);
        if self.memory().step_failed.as_ref() == Some(&failed) {
            return Ok(());
        }
        let note = self.note(By::Gateway, Cause::Refused(cause));
        let refused = Refused {
            account: Some(standing.account.clone()),
            artifact: None,
            asked: None,
            note,
        };
        self.ports.store.refused(refused).await?;
        self.memory().step_failed = Some(failed);
        Ok(())
    }

    pub(super) async fn run_was_refused(
        &self,
        signed_in: &SignedIn,
        from: &AccountStanding,
    ) -> Result<(), Halt> {
        let _turn = self.door.turn().await;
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
        let whole = |problem| Halt::from(problem).whole_computer();
        let mut pages = Pages::at_most(MOST_SHELF_PAGES);
        loop {
            let page = self
                .ports
                .service
                .shelves(signed_in, pages.after())
                .await
                .map_err(whole)?;
            let mine = page
                .items
                .iter()
                .find(|one| one.gateway == signed_in.gateway);
            if let Some(shelf) = mine {
                return Ok(Some(shelf.run));
            }
            if !pages.has_more(page.next).map_err(whole)? {
                return Ok(None);
            }
        }
    }
}
