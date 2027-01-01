use crate::mcp_servers::application::{BuiltInFuture, BuiltInServer, OfferedFuture};
use nessa_sdk::{mcp_skills::SkillCatalog, sessions::SessionId};
use serde_json::{json, Value};
use std::sync::Arc;
use tokio::sync::watch;

const CREATE_THREAD: &str = "create_thread";
const REFUSED: &str = "nobody_goes_on_here: this thread's turns run on a machine of its own, where nothing goes on after a turn. Do the work in this turn.";

pub(super) fn offered(
    thread_machine: bool,
    conversation: Arc<dyn BuiltInServer>,
    background: Arc<dyn BuiltInServer>,
) -> Vec<Arc<dyn BuiltInServer>> {
    if thread_machine {
        vec![Arc::new(WithoutThreads(conversation))]
    } else {
        vec![conversation, background]
    }
}

fn without_threads(mut tools: Vec<Value>) -> Vec<Value> {
    tools.retain(|tool| tool["name"] != CREATE_THREAD);
    tools
}

struct WithoutThreads(Arc<dyn BuiltInServer>);

impl BuiltInServer for WithoutThreads {
    fn name(&self) -> &str {
        self.0.name()
    }

    fn configuration(&self) -> Vec<String> {
        let mut configuration = self.0.configuration();
        configuration.push(format!("without/{CREATE_THREAD}"));
        configuration
    }

    fn tools(&self) -> Vec<Value> {
        without_threads(self.0.tools())
    }

    fn offered(&self, session: &SessionId) -> OfferedFuture {
        let offered = self.0.offered(session);
        Box::pin(async move { without_threads(offered.await) })
    }

    fn skills(&self) -> Option<&SkillCatalog> {
        self.0.skills()
    }

    fn person_credentials(&self) -> bool {
        self.0.person_credentials()
    }

    fn call(
        &self,
        session: &SessionId,
        call: String,
        tool: String,
        arguments: Value,
        stop: watch::Receiver<bool>,
    ) -> BuiltInFuture {
        if tool == CREATE_THREAD {
            return Box::pin(async {
                json!({"isError": true, "content": [{"type": "text", "text": REFUSED}]}).into()
            });
        }
        self.0.call(session, call, tool, arguments, stop)
    }
}

#[cfg(test)]
#[path = "../../tests/composition/thread_machine_tools.rs"]
mod tests;
