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

struct Held {
    setup: Setup,
    form: Option<Form>,
    plan: Option<Plan>,
    trouble: Option<StackError>,
}

pub struct SetupSession<S, R> {
    stacks: S,
    releases: R,
    release: Release,
    poll: Duration,
    held: Mutex<Held>,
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
            }),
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

    pub async fn begin(&self) {
        let run = self.held().setup.run();
        self.perform(VecDeque::from([(run, Effect::Look)])).await;
    }

    pub async fn plan(&self, form: Option<Form>) {
        self.held().form = form;
        self.press(Event::PlanPressed).await;
    }

    pub async fn back(&self) {
        self.press(Event::BackPressed).await;
    }

    pub async fn approve(&self) {
        self.press(Event::ApprovePressed).await;
    }

    pub async fn remove(&self) {
        self.press(Event::RemovePressed).await;
    }

    pub async fn again(&self) {
        self.press(Event::AgainPressed).await;
    }

    async fn press(&self, event: Event) {
        let effects = self.feed(event);
        self.perform(effects).await;
    }

    fn feed(&self, event: Event) -> VecDeque<(Run, Effect)> {
        let mut held = self.held();
        let (setup, effects) = held.setup.apply(event);
        if setup != held.setup {
            held.trouble = None;
        }
        held.setup = setup;
        let run = held.setup.run();
        effects.into_iter().map(|effect| (run, effect)).collect()
    }

    fn trouble(&self, run: Run, error: StackError) {
        let mut held = self.held();
        if held.setup.run() == run {
            held.trouble = Some(error);
        }
    }

    async fn perform(&self, mut queue: VecDeque<(Run, Effect)>) {
        while let Some((run, effect)) = queue.pop_front() {
            match self.answer(run, effect).await {
                Ok(Some(event)) => queue.extend(self.feed(event)),
                Ok(None) => {}
                Err(error) => self.trouble(run, error),
            }
        }
    }

    async fn answer(&self, run: Run, effect: Effect) -> Result<Option<Event>, StackError> {
        match effect {
            Effect::Look => {
                let seen = self.stacks.look(&self.release).await?;
                Ok(Some(Event::Looked { run, seen }))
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
                        self.held().plan = Some(plan);
                        Ok(Some(Event::Planned { run, set }))
                    }
                    None => Ok(Some(Event::PlanRefused { run })),
                }
            }
            Effect::Discard { set, offer } => {
                self.stacks.discard(&set, offer).await?;
                Ok(None)
            }
            Effect::Execute { set } => {
                let mut asks = 0;
                loop {
                    asks += 1;
                    match self.stacks.execute(&set).await {
                        Ok(answer) => return Ok(Some(Event::Executed { run, answer })),
                        Err(error) if asks >= LOST_EXECUTE_ASKS => return Err(error),
                        Err(StackError::Denied(reason)) => return Err(StackError::Denied(reason)),
                        Err(StackError::Unavailable(_)) => {
                            let lost = Event::Executed {
                                run,
                                answer: ExecuteAnswer::Lost,
                            };
                            if self.feed(lost).is_empty() {
                                return Ok(None);
                            }
                            nessa_timer::clock::sleep(self.poll).await;
                        }
                    }
                }
            }
            Effect::Follow => loop {
                if self.held().setup.run() != run {
                    return Ok(None);
                }
                if let Some(settled) = self.stacks.settled().await? {
                    return Ok(Some(Event::Settled { run, settled }));
                }
                nessa_timer::clock::sleep(self.poll).await;
            },
            Effect::Protect => {
                self.stacks.protect().await?;
                Ok(Some(Event::Protected { run }))
            }
            Effect::AskRelease => {
                let serves = self.releases.serves(&self.release).await?;
                Ok(Some(Event::Served { run, serves }))
            }
            Effect::Remove => {
                self.stacks.remove().await?;
                Ok(Some(Event::Removed { run }))
            }
        }
    }
}
