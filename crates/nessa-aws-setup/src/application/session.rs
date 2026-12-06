use super::ports::{Change, Form, Plan, Release, Releases, StackError, Stacks};
use crate::domain::{Effect, Event, ExecuteAnswer, Run, Setup, Step};
use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::Duration;

const LOST_EXECUTE_ASKS: u32 = 5;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct View {
    pub run: Run,
    pub step: Step,
    pub changes: Vec<Change>,
    pub trouble: Option<StackError>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Press {
    Plan(Option<Form>),
    Back,
    Approve,
    Remove,
    Again,
}

pub struct Work(VecDeque<(Run, Effect)>);

enum Carried {
    Nothing,
    Form(Option<Form>),
    Plan(Plan),
}

struct Held {
    setup: Setup,
    form: Option<Form>,
    plan: Option<Plan>,
    trouble: Option<StackError>,
    lost_executes: u32,
    left: bool,
}

pub struct SetupSession<S, R> {
    stacks: S,
    releases: R,
    release: Release,
    poll: Duration,
    held: Mutex<Held>,
    gone: tokio::sync::Notify,
}

impl<S: Stacks, R: Releases> SetupSession<S, R> {
    pub fn new(stacks: S, releases: R, release: Release, poll: Duration) -> Self {
        let (setup, _) = Setup::start();
        Self {
            stacks,
            releases,
            release,
            poll,
            held: Mutex::new(Held {
                setup,
                form: None,
                plan: None,
                trouble: None,
                lost_executes: 0,
                left: false,
            }),
            gone: tokio::sync::Notify::new(),
        }
    }

    fn held(&self) -> std::sync::MutexGuard<'_, Held> {
        self.held
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn view(&self) -> View {
        let held = self.held();
        let changes = match (held.setup.step(), &held.plan) {
            (Step::Shown { set, .. } | Step::Executing { set }, Some(plan)) if plan.set == *set => {
                plan.changes.clone()
            }
            _ => Vec::new(),
        };
        View {
            run: held.setup.run(),
            step: held.setup.step().clone(),
            changes,
            trouble: held.trouble.clone(),
        }
    }

    pub fn look(&self) -> Work {
        let run = self.held().setup.run();
        Work(VecDeque::from([(run, Effect::Look)]))
    }

    pub fn take(&self, run: u64, press: Press) -> Option<Work> {
        let (event, carried) = Self::event(press);
        self.feed_at(Some(run), event, carried).map(Work)
    }

    fn event(press: Press) -> (Event, Carried) {
        match press {
            Press::Plan(form) => (Event::PlanPressed, Carried::Form(form)),
            Press::Back => (Event::BackPressed, Carried::Nothing),
            Press::Approve => (Event::ApprovePressed, Carried::Nothing),
            Press::Remove => (Event::RemovePressed, Carried::Nothing),
            Press::Again => (Event::AgainPressed, Carried::Nothing),
        }
    }

    fn pressed(&self, press: Press) -> Work {
        let (event, carried) = Self::event(press);
        Work(self.feed(event, carried))
    }

    pub async fn finish(&self, work: Work) {
        let gone = self.gone.notified();
        tokio::pin!(gone);
        gone.as_mut().enable();
        if self.held().left {
            return;
        }
        tokio::select! {
            () = gone => {}
            () = self.perform(work.0) => {}
        }
    }

    pub fn leave(&self) {
        self.held().left = true;
        self.gone.notify_waiters();
    }

    pub async fn begin(&self) {
        self.finish(self.look()).await;
    }

    pub async fn plan(&self, form: Option<Form>) {
        self.finish(self.pressed(Press::Plan(form))).await;
    }

    pub async fn back(&self) {
        self.finish(self.pressed(Press::Back)).await;
    }

    pub async fn approve(&self) {
        self.finish(self.pressed(Press::Approve)).await;
    }

    pub async fn remove(&self) {
        self.finish(self.pressed(Press::Remove)).await;
    }

    pub async fn again(&self) {
        self.finish(self.pressed(Press::Again)).await;
    }

    fn feed(&self, event: Event, carried: Carried) -> VecDeque<(Run, Effect)> {
        self.feed_at(None, event, carried).unwrap_or_default()
    }

    fn feed_at(
        &self,
        seen: Option<u64>,
        event: Event,
        carried: Carried,
    ) -> Option<VecDeque<(Run, Effect)>> {
        let mut held = self.held();
        if held.left || seen.is_some_and(|seen| seen != held.setup.run().get()) {
            return None;
        }
        let (setup, effects) = held.setup.apply(event);
        if setup != held.setup {
            held.trouble = None;
            held.lost_executes = 0;
            match carried {
                Carried::Nothing => {}
                Carried::Form(form) => held.form = form,
                Carried::Plan(plan) => held.plan = Some(plan),
            }
        }
        held.setup = setup;
        let run = held.setup.run();
        Some(effects.into_iter().map(|effect| (run, effect)).collect())
    }

    fn owns(&self, run: Run, effect: &Effect) -> bool {
        let held = self.held();
        if held.left || held.setup.run() != run {
            return false;
        }
        match (effect, held.setup.step()) {
            (Effect::Look, Step::Looking)
            | (Effect::Plan(_), Step::Planning(_))
            | (Effect::Follow, Step::Following { .. })
            | (Effect::Protect, Step::Protecting | Step::Repairing { .. })
            | (Effect::AskRelease, Step::Verifying)
            | (Effect::Remove, Step::Removing)
            | (Effect::Discard { .. }, _) => true,
            (Effect::Execute { set }, Step::Executing { set: executing }) => set == executing,
            _ => false,
        }
    }

    fn trouble(&self, run: Run, error: StackError) {
        let mut held = self.held();
        if held.setup.run() == run {
            held.trouble = Some(error);
        }
    }

    async fn perform(&self, mut queue: VecDeque<(Run, Effect)>) {
        while let Some((run, effect)) = queue.pop_front() {
            if !self.owns(run, &effect) {
                continue;
            }
            match self.answer(run, effect).await {
                Ok(Some((event, carried))) => queue.extend(self.feed(event, carried)),
                Ok(None) => {}
                Err(error) => self.trouble(run, error),
            }
        }
    }

    async fn answer(
        &self,
        run: Run,
        effect: Effect,
    ) -> Result<Option<(Event, Carried)>, StackError> {
        let plain = |event| Ok(Some((event, Carried::Nothing)));
        match effect {
            Effect::Look => {
                let seen = self.stacks.look(&self.release).await?;
                plain(Event::Looked { run, seen })
            }
            Effect::Plan(offer) => {
                let form = self.held().form.clone();
                match self
                    .stacks
                    .plan(run, offer, form.as_ref(), &self.release)
                    .await?
                {
                    Some(plan) => {
                        let set = plan.set.clone();
                        Ok(Some((Event::Planned { run, set }, Carried::Plan(plan))))
                    }
                    None => plain(Event::PlanRefused { run }),
                }
            }
            Effect::Discard { set } => {
                self.stacks.discard(&set).await?;
                Ok(None)
            }
            Effect::Execute { set } => match self.stacks.execute(&set).await {
                Ok(answer) => plain(Event::Executed { run, answer }),
                Err(error @ (StackError::Denied(_) | StackError::Stuck(_))) => Err(error),
                Err(StackError::Unavailable(reason)) => {
                    let asks = {
                        let mut held = self.held();
                        held.lost_executes += 1;
                        held.lost_executes
                    };
                    if asks >= LOST_EXECUTE_ASKS {
                        return Err(StackError::Unavailable(reason));
                    }
                    nessa_timer::clock::sleep(self.poll).await;
                    plain(Event::Executed {
                        run,
                        answer: ExecuteAnswer::Lost,
                    })
                }
            },
            Effect::Follow => loop {
                {
                    let held = self.held();
                    if held.left || held.setup.run() != run {
                        return Ok(None);
                    }
                }
                if let Some(settled) = self.stacks.settled().await? {
                    return plain(Event::Settled { run, settled });
                }
                nessa_timer::clock::sleep(self.poll).await;
            },
            Effect::Protect => {
                self.stacks.protect().await?;
                plain(Event::Protected { run })
            }
            Effect::AskRelease => {
                let serves = self.releases.serves(&self.release).await?;
                plain(Event::Served { run, serves })
            }
            Effect::Remove => {
                self.stacks.remove().await?;
                plain(Event::Removed { run })
            }
        }
    }
}
