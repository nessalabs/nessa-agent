use super::{BuiltInFuture, BuiltInServer, OfferedFuture};
use nessa_agent_domain::{agent_execution::sessions::SessionId, mcp_skills::SkillCatalog};
use serde_json::{json, Value};
use std::sync::Arc;
use tokio::sync::watch;

pub struct WithoutTool {
    pub server: Arc<dyn BuiltInServer>,
    pub tool: &'static str,
    pub refused: &'static str,
}

fn without(tool: &str, mut tools: Vec<Value>) -> Vec<Value> {
    tools.retain(|each| each["name"] != tool);
    tools
}

impl BuiltInServer for WithoutTool {
    fn name(&self) -> &str {
        self.server.name()
    }

    fn configuration(&self) -> Vec<String> {
        let mut configuration = self.server.configuration();
        configuration.push(format!("without/{}", self.tool));
        configuration
    }

    fn tools(&self) -> Vec<Value> {
        without(self.tool, self.server.tools())
    }

    fn offered(&self, session: &SessionId) -> OfferedFuture {
        let (offered, tool) = (self.server.offered(session), self.tool);
        Box::pin(async move { without(tool, offered.await) })
    }

    fn skills(&self) -> Option<&SkillCatalog> {
        self.server.skills()
    }

    fn person_credentials(&self) -> bool {
        self.server.person_credentials()
    }

    fn call(
        &self,
        session: &SessionId,
        call: String,
        tool: String,
        arguments: Value,
        stop: watch::Receiver<bool>,
    ) -> BuiltInFuture {
        if tool == self.tool {
            let refused = self.refused;
            return Box::pin(async move {
                json!({"isError": true, "content": [{"type": "text", "text": refused}]}).into()
            });
        }
        self.server.call(session, call, tool, arguments, stop)
    }
}
