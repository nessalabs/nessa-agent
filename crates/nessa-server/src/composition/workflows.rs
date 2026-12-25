use std::{path::Path, sync::Arc};

use async_trait::async_trait;
use nessa_conversation::application::ConversationService;
use nessa_gateway_work::workflows::{ServiceAgents, ServiceMakers, ShownWorkflows};
use nessa_workflows::{
    application::{StepWork, WorkflowParts, Workflows},
    domain::Owner,
};
use nessa_workflows_keel::{
    in_background, KeelEngine, KeelTimes, ProcessScripts, ScriptLimits, SqlWorkflows, WallClock,
    WorkflowDatabase,
};
use serde_json::Value;
use tokio::sync::watch;

use super::local_auth::conversation_root;
use crate::product::shown_workflows::{
    ShownWorkflows as Followable, WorkflowsOwner, WorkflowsPicture,
};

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

pub(super) fn shown(workflows: Option<&Arc<Workflows>>) -> Option<Arc<dyn Followable>> {
    let workflows = workflows?.clone();
    Some(Arc::new(Pictures(ShownWorkflows(workflows))))
}

struct Pictures(ShownWorkflows);

#[async_trait]
impl Followable for Pictures {
    fn changes(&self) -> watch::Receiver<u64> {
        self.0.changes()
    }

    async fn shown(
        &self,
        owner: &WorkflowsOwner,
        what: &WorkflowsPicture,
    ) -> Result<Value, &'static str> {
        let owner = Owner {
            organization: owner.organization.clone(),
            person: owner.person.clone(),
        };
        match what {
            WorkflowsPicture::List => self.0.list(&owner).await,
            WorkflowsPicture::RunsOf(workflow) => self.0.runs(&owner, workflow).await,
            WorkflowsPicture::Run(run) => self.0.run(&owner, run).await,
        }
    }
}
