use super::ledger::{Asking, Audited, Ledger};
use super::ports::{Answer, Change, Form, Release, Releases, StackError, Stacks, Write};
use crate::domain::{ChangeSetId, Effect, Event, ExecuteAnswer, Progress, Run, Seen, Setup, Step};
use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::Duration;

const LAST_WATCH: Duration = Duration::from_secs(10);
const LOST_EXECUTE_ASKS: u32 = 5;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct View {
    pub run: Run,
    pub step: Step,
    pub form: Option<Form>,
    pub changes: Vec<Change>,
    pub progress: Progress,
    pub trouble: Option<StackError>,
    pub unrecorded: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Press {
    Plan(Option<Form>),
    Back,
    Approve,
    Remove,
    Again,
}

enum Task {
    Effect(Effect),
    Show(ChangeSetId),
}

struct Due {
    run: Run,
    task: Task,
}

enum Did {
    Fed(Event, Carried),
    Nothing,
    Made(ChangeSetId),
    Unshown(ChangeSetId, StackError),
}

pub struct Work(VecDeque<Due>);

type Told = (Asking, Result<Answer, StackError>);

enum Carried {
    Nothing,
    Form(Option<Form>),
    Changes(Vec<Change>),
}

struct Held {
    setup: Setup,
    form: Option<Form>,
    changes: Vec<Change>,
    progress: Progress,
    trouble: Option<StackError>,
    lost_executes: u32,
    left: bool,
    ledger: Ledger,
}

pub struct SetupSession<S, R> {
    stacks: S,
    releases: R,
    release: Release,
    poll: Duration,
    held: Mutex<Held>,
    gone: tokio::sync::Notify,
}

fn write_of(effect: &Effect) -> Option<Write> {
    match effect {
        Effect::Plan(offer) => Some(Write::Plan(*offer)),
        Effect::Discard { set } => Some(Write::Discard(set.clone())),
        Effect::Execute { set } => Some(Write::Execute(set.clone())),
        Effect::Protect => Some(Write::Protect),
        Effect::Remove => Some(Write::Remove),
        Effect::Look | Effect::Follow | Effect::AskRelease => None,
    }
}

fn answer_of(answered: &Result<Did, StackError>) -> Result<Answer, StackError> {
    match answered {
        Err(error) => Err(error.clone()),
        Ok(Did::Made(set)) => Ok(Answer::Planned(Some(set.clone()))),
        Ok(Did::Fed(Event::PlanRefused { .. }, _)) => Ok(Answer::Planned(None)),
        Ok(Did::Fed(Event::Executed { answer, .. }, _)) => Ok(Answer::Executed(*answer)),
        Ok(_) => Ok(Answer::Done),
    }
}

impl<S: Stacks, R: Releases> SetupSession<S, R> {
    pub fn new(stacks: S, releases: R, release: Release, poll: Duration, audited: Audited) -> Self {
        let (setup, _) = Setup::start();
        Self {
            stacks,
            releases,
            release,
            poll,
            held: Mutex::new(Held {
                setup,
                form: None,
                changes: Vec::new(),
                progress: Progress::default(),
                trouble: None,
                lost_executes: 0,
                left: false,
                ledger: Ledger::new(audited),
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
        View {
            run: held.setup.run(),
            step: held.setup.step().clone(),
            form: held.form.clone(),
            changes: held.changes.clone(),
            progress: held.progress.clone(),
            trouble: held.trouble.clone(),
            unrecorded: held.ledger.unrecorded().cloned(),
        }
    }

    pub fn look(&self) -> Work {
        let run = self.held().setup.run();
        Work(VecDeque::from([Due {
            run,
            task: Task::Effect(Effect::Look),
        }]))
    }

    pub fn take(&self, run: u64, press: Press, by: &str) -> Option<Work> {
        let (event, carried) = Self::event(press);
        self.feed_at(Some((run, by)), None, event, carried)
            .map(Work)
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

    pub fn leave(&self, by: &str) -> Result<(), String> {
        let left = {
            let mut held = self.held();
            if held.left {
                return Ok(());
            }
            held.left = true;
            held.ledger.left(by)
        };
        self.gone.notify_waiters();
        left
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

    fn feed(&self, event: Event, carried: Carried) -> VecDeque<Due> {
        self.feed_at(None, None, event, carried).unwrap_or_default()
    }

    fn feed_at(
        &self,
        seen: Option<(u64, &str)>,
        told: Option<Told>,
        event: Event,
        carried: Carried,
    ) -> Option<VecDeque<Due>> {
        let mut held = self.held();
        let applying = told.and_then(|(asking, answer)| held.ledger.answered(asking, answer));
        if let Some(applying) = applying {
            let taken = !held.left
                && matches!(
                    (&event, held.setup.step()),
                    (Event::Executed { run, .. }, Step::Executing { .. })
                        if *run == held.setup.run()
                );
            if taken {
                held.ledger.follow(applying);
            } else {
                held.ledger.unfollowed(&applying);
            }
        }
        if held.left || seen.is_some_and(|(seen, _)| seen != held.setup.run().get()) {
            return None;
        }
        let settled = match &event {
            Event::Settled { settled, .. } => Some(settled.clone()),
            _ => None,
        };
        let (setup, effects) = held.setup.apply(event);
        if setup != held.setup {
            if let Some(settled) = &settled {
                held.ledger.settled(settled);
            }
            held.trouble = None;
            held.lost_executes = 0;
            if setup.run() != held.setup.run() {
                held.changes.clear();
                held.progress = Progress::default();
            }
            if let Some((_, by)) = seen {
                held.ledger.pressed_by(by);
            }
            match carried {
                Carried::Nothing => {}
                Carried::Form(form) => held.form = form,
                Carried::Changes(changes) => held.changes = changes,
            }
        }
        held.setup = setup;
        if !matches!(
            held.setup.step(),
            Step::Looking | Step::Executing { .. } | Step::Following { .. }
        ) {
            held.ledger.rested();
        }
        let run = held.setup.run();
        Some(
            effects
                .into_iter()
                .map(|effect| Due {
                    run,
                    task: Task::Effect(effect),
                })
                .collect(),
        )
    }

    fn admits(&self, due: &Due) -> Option<Option<Asking>> {
        let mut held = self.held();
        if held.left || held.setup.run() != due.run {
            return None;
        }
        let effect = match &due.task {
            Task::Effect(effect) => effect,
            Task::Show(_) => {
                return matches!(held.setup.step(), Step::Planning(_)).then_some(None);
            }
        };
        let owned = match (effect, held.setup.step()) {
            (Effect::Look, Step::Looking)
            | (Effect::Plan(_), Step::Planning(_))
            | (Effect::Follow, Step::Following { .. })
            | (Effect::Protect, Step::Protecting(_) | Step::Repairing { .. })
            | (Effect::AskRelease, Step::Verifying(_))
            | (Effect::Remove, Step::Removing)
            | (Effect::Discard { .. }, _) => true,
            (Effect::Execute { set }, Step::Executing { set: executing, .. }) => set == executing,
            _ => false,
        };
        if !owned {
            return None;
        }
        match write_of(effect) {
            Some(write) => held.ledger.ask(due.run, write).map(Some),
            None => Some(None),
        }
    }

    fn trouble(&self, run: Run, error: StackError) {
        let mut held = self.held();
        if held.setup.run() == run {
            held.trouble.get_or_insert(error);
        }
    }

    async fn watch(&self, run: Run) {
        let unlisted = self.held().changes.is_empty();
        let asked = if unlisted {
            self.stacks.asked().await.ok()
        } else {
            None
        };
        let progress = self.stacks.progress().await.ok();
        let mut held = self.held();
        if held.left || held.setup.run() != run {
            return;
        }
        if let Some(asked) = asked {
            held.changes = asked;
        }
        if let Some(progress) = progress {
            held.progress = progress;
        }
    }

    async fn perform(&self, mut queue: VecDeque<Due>) {
        while let Some(due) = queue.pop_front() {
            let Some(asking) = self.admits(&due) else {
                continue;
            };
            let Due { run, task } = due;
            let answered = self.answer(run, task).await;
            let told = asking.map(|asking| (asking, answer_of(&answered)));
            let answered = match answered {
                Ok(Did::Fed(event, carried)) => {
                    queue.extend(self.feed_at(None, told, event, carried).unwrap_or_default());
                    continue;
                }
                other => other,
            };
            if let Some((asking, answer)) = told {
                let mut held = self.held();
                if let Some(applying) = held.ledger.answered(asking, answer) {
                    held.ledger.unfollowed(&applying);
                }
            }
            match answered {
                Ok(Did::Fed(..) | Did::Nothing) => {}
                Ok(Did::Made(set)) => queue.push_front(Due {
                    run,
                    task: Task::Show(set),
                }),
                Ok(Did::Unshown(set, error)) => {
                    self.trouble(run, error);
                    queue.push_front(Due {
                        run,
                        task: Task::Effect(Effect::Discard { set }),
                    });
                }
                Err(error) => self.trouble(run, error),
            }
        }
    }

    async fn answer(&self, run: Run, task: Task) -> Result<Did, StackError> {
        let plain = |event| Ok(Did::Fed(event, Carried::Nothing));
        let effect = match task {
            Task::Effect(effect) => effect,
            Task::Show(set) => {
                return Ok(match self.stacks.shown(&set).await {
                    Ok(changes) => Did::Fed(Event::Planned { run, set }, Carried::Changes(changes)),
                    Err(error) => Did::Unshown(set, error),
                });
            }
        };
        match effect {
            Effect::Look => {
                let seen = self.stacks.look(&self.release).await?;
                if seen == Seen::FirstCreationFailed {
                    let _ = nessa_timer::clock::timeout(LAST_WATCH, self.watch(run)).await;
                }
                plain(Event::Looked { run, seen })
            }
            Effect::Plan(offer) => {
                let form = self.held().form.clone();
                match self
                    .stacks
                    .plan(run, offer, form.as_ref(), &self.release)
                    .await?
                {
                    Some(set) => Ok(Did::Made(set)),
                    None => plain(Event::PlanRefused { run }),
                }
            }
            Effect::Discard { set } => {
                self.stacks.discard(&set).await?;
                Ok(Did::Nothing)
            }
            Effect::Execute { set } => match self.stacks.execute(&set).await {
                Ok(answer) => plain(Event::Executed { run, answer }),
                Err(
                    error @ (StackError::SignedOut(_)
                    | StackError::Denied(_)
                    | StackError::Stuck(_)),
                ) => Err(error),
                Err(StackError::Unavailable(reason)) => {
                    let asks = {
                        let mut held = self.held();
                        if held.left || held.setup.run() != run {
                            return plain(Event::Executed {
                                run,
                                answer: ExecuteAnswer::Lost,
                            });
                        }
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
                        return Ok(Did::Nothing);
                    }
                }
                let settled = self.stacks.settled().await?;
                if let Some(settled) = settled {
                    let _ = nessa_timer::clock::timeout(LAST_WATCH, self.watch(run)).await;
                    return plain(Event::Settled { run, settled });
                }
                self.watch(run).await;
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
