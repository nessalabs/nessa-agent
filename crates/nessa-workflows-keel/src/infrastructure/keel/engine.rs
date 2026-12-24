use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, Weak},
    time::Duration,
};

use async_trait::async_trait;
use keel_rt::{
    DefinitionError, ExecutionContext, ExecutionHandle, ExecutionSnapshot, ExecutionState,
    NodeOutcome, NodeSnapshot, NodeState, Recover, Resume, Runtime, WorkflowDefinition,
};

use super::{
    gave::{ended, failed, passed_by, problem, ran, standing},
    state::KeelState,
};
use crate::infrastructure::sql::WorkflowDatabase;
use nessa_timer::clock;
use nessa_workflows::{
    application::{
        answered_way, EngineProblem, EngineView, StepProblem, StepStanding, StepWork,
        WorkflowEngine,
    },
    domain::{
        life::End,
        route::{turn, Turn},
        workflow::{Does, StepId, Workflow},
        RunId,
    },
};

const STEP: &str = "step";
const SIDE_BY_SIDE: usize = 8;
const SAVED_WITHIN: u32 = 50;
const LOOK_AGAIN: Duration = Duration::from_millis(100);

pub struct KeelEngine {
    runtime: Arc<Runtime>,
    state: KeelState,
    work: Arc<StepWork>,
    going: Mutex<HashMap<RunId, Going>>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Going {
    Opening,
    Live,
}

struct Held<'a> {
    engine: &'a KeelEngine,
    run: &'a RunId,
}

impl<'a> Held<'a> {
    fn opening(engine: &'a KeelEngine, run: &'a RunId) -> Self {
        engine.going().insert(run.clone(), Going::Opening);
        Self { engine, run }
    }

    fn live(&self) {
        self.engine.going().insert(self.run.clone(), Going::Live);
    }
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        self.engine.going().remove(self.run);
    }
}

fn unavailable(problem: impl std::fmt::Display) -> EngineProblem {
    EngineProblem::Unavailable(problem.to_string())
}

fn definition(run: &RunId, workflow: &Workflow) -> Result<WorkflowDefinition, DefinitionError> {
    let mut graph = WorkflowDefinition::builder(run.as_str());
    for step in workflow.steps() {
        graph = graph.node(step.id.as_str(), STEP);
    }
    for link in workflow.links() {
        graph = graph.edge(link.from.as_str(), link.to.as_str());
    }
    graph.build()
}

fn end(state: ExecutionState) -> Option<End> {
    match state {
        ExecutionState::Created | ExecutionState::Running | ExecutionState::Waiting => None,
        ExecutionState::Succeeded => Some(End::Done),
        ExecutionState::Failed | ExecutionState::Completed => Some(End::Failed),
        ExecutionState::Cancelled => Some(End::Stopped),
    }
}

fn seen(node: &NodeSnapshot) -> StepStanding {
    match &node.state {
        NodeState::Pending | NodeState::Ready { .. } => StepStanding::Next,
        NodeState::Running { .. } => StepStanding::Now,
        NodeState::Waiting { .. } => StepStanding::Asking,
        NodeState::Cancelled if node.attempt == 0 => StepStanding::Next,
        NodeState::Cancelled => StepStanding::CutOff,
        NodeState::TimedOut => StepStanding::Failed(StepProblem::Broken("timed out".into())),
        NodeState::Succeeded => node.output.as_ref().map_or_else(
            || StepStanding::Failed(StepProblem::Broken("nothing was kept".into())),
            standing,
        ),
        NodeState::Failed => {
            let kept = node.last_error.as_ref().map_or("", |error| &error.message);
            StepStanding::Failed(problem(kept))
        }
    }
}

fn view(snapshot: &ExecutionSnapshot, tries: u32) -> EngineView {
    let steps = snapshot
        .iter_nodes()
        .filter_map(|(id, node)| Some((StepId::new(id.as_str())?, seen(node))));
    EngineView {
        end: end(snapshot.state),
        tries,
        steps: steps.collect(),
    }
}

async fn step(
    context: &ExecutionContext,
    runtime: &Runtime,
    work: &StepWork,
) -> Result<NodeOutcome, StepProblem> {
    let broken = |why: String| StepProblem::Broken(why);
    let snapshot = runtime.inspect(&context.execution_id).await;
    let snapshot = snapshot.ok_or_else(|| broken("the run is gone".into()))?;
    let run = RunId::new(snapshot.workflow_id.as_str());
    let run = run.ok_or_else(|| broken("not a run".into()))?;
    let kept = work.order(&run).await;
    let kept = kept.map_err(|problem| broken(format!("{problem:?}")))?;
    let id = StepId::new(context.node_id.as_str());
    let id = id.ok_or_else(|| broken("not a step".into()))?;
    let does = kept.workflow.step(&id).map(|step| &step.does);
    if does != Some(&Does::Start) {
        let before = kept.workflow.links_to(&id).filter_map(|link| {
            let gave = context.inputs.get(&link.from.as_str().into())?;
            Some(ended(gave).map(|ended| (link.way, ended)))
        });
        let before = before.collect::<Result<Vec<_>, _>>()?;
        if turn(before.into_iter()) == Turn::PassBy {
            return passed_by();
        }
    }
    if matches!(does, Some(Does::Ask { .. })) {
        return Ok(NodeOutcome::Waiting {
            token: context.resume_token.clone(),
        });
    }
    let (way, gave) = work
        .gives(&kept, &id, &view(&snapshot, kept.life.tries()))
        .await?;
    ran(way, gave, kept.life.tries())
}

impl KeelEngine {
    pub fn new(database: WorkflowDatabase, work: StepWork) -> Self {
        let state = KeelState::new(database);
        let work = Arc::new(work);
        let itself: Arc<OnceLock<Weak<Runtime>>> = Arc::default();
        let (given, runs) = (work.clone(), itself.clone());
        let runtime = Runtime::builder()
            .store(state.clone())
            .concurrency(SIDE_BY_SIDE)
            .register_fn(STEP, move |context: ExecutionContext| {
                let (work, runs) = (given.clone(), runs.clone());
                async move {
                    let Some(runtime) = runs.get().and_then(Weak::upgrade) else {
                        return failed(StepProblem::Broken("the engine is gone".into()));
                    };
                    let done = step(&context, &runtime, &work).await;
                    done.unwrap_or_else(failed)
                }
            })
            .build();
        let runtime = Arc::new(runtime);
        let _first_and_only = itself.set(Arc::downgrade(&runtime));
        Self {
            runtime,
            state,
            work,
            going: Mutex::default(),
        }
    }

    fn going(&self) -> MutexGuard<'_, HashMap<RunId, Going>> {
        self.going.lock().unwrap_or_else(PoisonError::into_inner)
    }

    async fn begin(&self, run: &RunId) -> Result<ExecutionHandle, EngineProblem> {
        let kept = self.work.order(run).await?;
        let graph = definition(run, &kept.workflow).map_err(unavailable)?;
        self.runtime.start_durable(graph).await.map_err(unavailable)
    }

    async fn saved_end(&self, run: &RunId) -> Result<End, EngineProblem> {
        for _ in 0..SAVED_WITHIN {
            let snapshot = self.snapshot(run).await?;
            if let Some(end) = snapshot.and_then(|snapshot| end(snapshot.state)) {
                return Ok(end);
            }
            clock::sleep(LOOK_AGAIN).await;
        }
        let let_go = "the engine let the run go";
        Err(EngineProblem::Unavailable(let_go.into()))
    }

    async fn snapshot(&self, run: &RunId) -> Result<Option<ExecutionSnapshot>, EngineProblem> {
        let Some(begun) = self.state.begun(run).await? else {
            return Ok(None);
        };
        let snapshot = self.runtime.inspect(&begun.execution).await;
        let gone = || EngineProblem::Unavailable("the engine's state can't be read".into());
        snapshot.map(Some).ok_or_else(gone)
    }
}

#[async_trait]
impl WorkflowEngine for KeelEngine {
    async fn go_on(&self, run: &RunId, tries: u32) -> Result<End, EngineProblem> {
        let held = Held::opening(self, run);
        let handle = match self.state.begun(run).await? {
            None => self.begin(run).await?,
            Some(begun) => {
                let snapshot = self.snapshot(run).await?;
                let ended = snapshot.and_then(|snapshot| end(snapshot.state));
                let recover = match ended {
                    None => Recover::Continue,
                    Some(End::Failed) if begun.tries < tries => Recover::RetryFailed,
                    Some(end) => return Ok(end),
                };
                if recover == Recover::Continue {
                    self.state.tried(run, tries).await?;
                }
                let resumed = self.runtime.resume_with(&begun.execution, recover).await;
                let handle = resumed.map_err(unavailable)?;
                if recover == Recover::RetryFailed {
                    if let Err(problem) = self.state.tried(run, tries).await {
                        tracing::warn!(?problem, "a workflow's try was not counted");
                    }
                }
                handle
            }
        };
        held.live();
        handle.wait().await;
        self.saved_end(run).await
    }

    async fn look(&self, run: &RunId) -> Result<Option<EngineView>, EngineProblem> {
        let Some(begun) = self.state.begun(run).await? else {
            return Ok(None);
        };
        let snapshot = self.snapshot(run).await?;
        Ok(snapshot.map(|snapshot| view(&snapshot, begun.tries)))
    }

    async fn answer(&self, run: &RunId, step: &StepId, yes: bool) -> Result<(), EngineProblem> {
        if self.going().get(run) != Some(&Going::Live) {
            return Err(EngineProblem::NotReady);
        }
        let snapshot = self.snapshot(run).await?.ok_or(EngineProblem::NotReady)?;
        let node = snapshot.node(&step.as_str().into());
        match node.map(|node| &node.state) {
            Some(NodeState::Waiting { token, .. }) => {
                let (way, gave) = answered_way(yes);
                let tries = self.work.order(run).await?.life.tries();
                let kept = ran(way, gave, tries)
                    .map_err(|problem| EngineProblem::Unavailable(format!("{problem:?}")))?;
                let told = self.runtime.complete(token.clone(), Resume::Complete(kept));
                told.await.map_err(unavailable)
            }
            Some(NodeState::Succeeded) => Ok(()),
            _ => Err(EngineProblem::NotReady),
        }
    }

    async fn stop(&self, run: &RunId) -> Result<(), EngineProblem> {
        if self.going().get(run) == Some(&Going::Opening) {
            return Err(EngineProblem::NotReady);
        }
        let Some(begun) = self.state.begun(run).await? else {
            return Err(EngineProblem::NotReady);
        };
        let stopped = self.runtime.cancel(&begun.execution).await;
        stopped.map_err(unavailable)
    }
}
