use std::{path::Path, sync::Arc};

use nessa_conversation::application::ConversationService;
use nessa_deployment::application::{each_run, Scheduler};
use nessa_gateway_work::workflows::{ServiceAgents, ServiceMakers};
use nessa_workflows::application::{StepWork, WorkflowParts, Workflows};
use nessa_workflows_keel::{
    in_background, KeelEngine, KeelTimes, ProcessScripts, ScriptLimits, SqlWorkflows, WallClock,
    WorkflowDatabase,
};

use super::local_auth::conversation_root;

pub(super) fn compose(
    namespace: &Path,
    conversations: Option<Arc<ConversationService>>,
) -> Option<Arc<Workflows>> {
    let conversations = conversations?;
    let root = conversation_root(namespace);
    if let Err(error) = nessa_local_storage::create_directory(&root) {
        tracing::error!(%error, "workflows are off this run: the data folder could not be made");
        return None;
    }
    let database = match WorkflowDatabase::open(&root.join("workflows.sqlite3")) {
        Ok(database) => database,
        Err(error) => {
            tracing::error!(
                ?error,
                "workflows are off this run: the store could not be opened"
            );
            return None;
        }
    };
    let program = match std::env::current_exe() {
        Ok(program) => program,
        Err(error) => {
            tracing::error!(%error, "workflows are off this run: this program was not found");
            return None;
        }
    };
    let store = Arc::new(SqlWorkflows::new(database.clone()));
    let agents = Arc::new(ServiceAgents::new(conversations.clone()));
    let scripts = Arc::new(ProcessScripts::new(program, ScriptLimits::default()));
    let work = StepWork {
        store: store.clone(),
        scripts: scripts.clone(),
        agents: agents.clone(),
    };
    Some(Workflows::new(WorkflowParts {
        store,
        engine: Arc::new(KeelEngine::new(database, work)),
        agents,
        scripts,
        times: Arc::new(KeelTimes::new(Arc::new(WallClock))),
        makers: Arc::new(ServiceMakers(conversations)),
        in_background,
    }))
}

pub(super) fn run(scheduler: &dyn Scheduler, workflows: Option<Arc<Workflows>>) {
    let Some(workflows) = workflows else {
        return;
    };
    scheduler.keep(
        "workflow_schedules",
        each_run(
            workflows.clone(),
            |due| async move { due.keep_time().await },
        ),
    );
    scheduler.spawn(
        "workflow_runs",
        Box::pin(async move {
            if let Err(problem) = workflows.go_on_with_all().await {
                tracing::error!(?problem, "workflow runs could not be read to go on");
            }
        }),
    );
}
