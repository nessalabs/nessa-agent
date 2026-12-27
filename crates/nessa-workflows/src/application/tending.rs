use std::{pin::pin, sync::Arc, time::Duration};

use nessa_timer::clock;
use tokio::sync::Notify;

use super::view::StepStanding;
use super::{
    engine::EngineProblem,
    step_work::AgentPlace,
    store::{Scheduled, StoreProblem},
    workflows::Workflows,
};
use crate::domain::{
    life::{End, Standing},
    workflow::{Does, StepId},
    RunId, WorkName,
};

const OWED_AGAIN: Duration = Duration::from_millis(100);
const BEGIN_AGAIN: Duration = Duration::from_secs(5);
const STOP_ATTEMPTS: u32 = 3;

enum Trouble {
    Store(StoreProblem),
    Engine(EngineProblem),
}

impl std::fmt::Display for Trouble {
    fn fmt(&self, to: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Store(problem) => write!(to, "store: {problem:?}"),
            Self::Engine(problem) => write!(to, "engine: {problem:?}"),
        }
    }
}

impl From<StoreProblem> for Trouble {
    fn from(problem: StoreProblem) -> Self {
        Self::Store(problem)
    }
}

impl From<EngineProblem> for Trouble {
    fn from(problem: EngineProblem) -> Self {
        Self::Engine(problem)
    }
}

impl Workflows {
    pub(super) fn tend(self: &Arc<Self>, run: RunId) {
        let mut tended = self.wakes();
        if let Some(wake) = tended.get(&run) {
            wake.notify_one();
            return;
        }
        let wake = Arc::new(Notify::new());
        tended.insert(run.clone(), wake.clone());
        drop(tended);
        let work = self.clone().tend_to_the_end(run, wake);
        (self.in_background)(Box::pin(work));
    }

    async fn tend_to_the_end(self: Arc<Self>, run: RunId, wake: Arc<Notify>) {
        loop {
            match self.tend_once(&run, &wake).await {
                Ok(()) => {
                    if self.let_go(&run).await {
                        return;
                    }
                }
                Err(Trouble::Store(StoreProblem::NotFound)) => {
                    self.wakes().remove(&run);
                    return;
                }
                Err(trouble) => {
                    tracing::warn!(%trouble, "a workflow's run waits to go on");
                    tokio::select! {
                        () = wake.notified() => {}
                        () = clock::sleep(BEGIN_AGAIN) => {}
                    }
                }
            }
        }
    }

    async fn let_go(&self, run: &RunId) -> bool {
        let wake = self.wakes().remove(run);
        let again = match self.store.run(run).await {
            Ok(kept) => kept.is_some_and(|kept| kept.life.is_looked_after()),
            Err(_) => true,
        };
        let mut tended = self.wakes();
        if !again || tended.contains_key(run) {
            return true;
        }
        if let Some(wake) = wake {
            tended.insert(run.clone(), wake);
        }
        false
    }

    async fn tend_once(&self, run: &RunId, wake: &Notify) -> Result<(), Trouble> {
        let kept = self.store.run(run).await?.ok_or(StoreProblem::NotFound)?;
        let end = match kept.life.standing() {
            Standing::Ended(_) => return Ok(()),
            Standing::Stopping => match self.stopped_at(run, kept.life.tries()).await? {
                Some(end) => end,
                None => self.gone_on(run, kept.life.tries(), wake).await?,
            },
            Standing::Open => self.gone_on(run, kept.life.tries(), wake).await?,
        };
        let left = self.stop_cut_off(run).await?;
        self.store.end(run, end, &left).await?;
        let what = Scheduled {
            owner: kept.owner,
            workflow: kept.of,
        };
        self.arm(&what).await;
        Ok(())
    }

    async fn stopped_at(&self, run: &RunId, tries: u32) -> Result<Option<End>, Trouble> {
        let Some(view) = self.engine.look(run).await? else {
            return Ok(Some(End::Stopped));
        };
        match view.end {
            Some(_) if view.tries < tries => Ok(Some(End::Stopped)),
            Some(end) => Ok(Some(end)),
            None => {
                self.engine.stop(run).await?;
                Ok(self.engine.look(run).await?.and_then(|view| view.end))
            }
        }
    }

    async fn gone_on(&self, run: &RunId, tries: u32, wake: &Notify) -> Result<End, Trouble> {
        let mut going = pin!(self.engine.go_on(run, tries));
        let mut owed = true;
        loop {
            tokio::select! {
                end = &mut going => return Ok(end?),
                () = wake.notified() => {}
                () = clock::sleep(OWED_AGAIN), if owed => {}
            }
            owed = !self.settled(run).await;
        }
    }

    async fn settled(&self, run: &RunId) -> bool {
        let settle = async {
            let kept = self.store.run(run).await?.ok_or(StoreProblem::NotFound)?;
            if kept.life.standing() == Standing::Stopping {
                self.engine.stop(run).await?;
                return Ok(false);
            }
            for answer in self.store.answers(run).await? {
                self.engine.answer(run, &answer.step, answer.yes).await?;
            }
            Ok::<_, Trouble>(true)
        };
        match settle.await {
            Ok(settled) => settled,
            Err(trouble) => {
                tracing::debug!(%trouble, "a workflow's run is told again");
                false
            }
        }
    }

    async fn stop_cut_off(&self, run: &RunId) -> Result<Vec<StepId>, Trouble> {
        let Some(view) = self.engine.look(run).await? else {
            return Ok(Vec::new());
        };
        let kept = self.store.run(run).await?.ok_or(StoreProblem::NotFound)?;
        let mut left = Vec::new();
        let tries = view.tries;
        for (id, standing) in view.steps {
            let agent = kept.workflow.step(&id).map(|step| &step.does);
            let Some(Does::Agent { session, .. }) = agent else {
                continue;
            };
            if standing != StepStanding::CutOff {
                continue;
            }
            let place = AgentPlace {
                owner: kept.owner.clone(),
                workflow: kept.of.clone(),
                name: WorkName {
                    run: run.clone(),
                    step: id.clone(),
                    tries,
                },
                session: session.clone(),
                begun_by: kept.begun_by.clone(),
            };
            if !self.agent_stopped(&place).await {
                left.push(id);
            }
        }
        Ok(left)
    }

    async fn agent_stopped(&self, place: &AgentPlace) -> bool {
        for attempt in 1..=STOP_ATTEMPTS {
            match self.agents.stop(place).await {
                Ok(()) => return true,
                Err(problem) => {
                    tracing::warn!(?problem, attempt, "a workflow's agent was not stopped");
                    clock::sleep(OWED_AGAIN * attempt).await;
                }
            }
        }
        false
    }
}
