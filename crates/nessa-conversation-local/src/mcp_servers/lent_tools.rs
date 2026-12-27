use nessa_conversation::mcp_servers::application::LentToolsFailure;
use nessa_conversation::mcp_servers::infrastructure::{
    ask_lent_tools, LENT_TOOLS_PASS_VARIABLE, LENT_TOOLS_SOCKET_VARIABLE,
};
use serde_json::Value;
use std::path::PathBuf;

pub struct ShellPass {
    socket: PathBuf,
    pass: String,
}

impl ShellPass {
    pub fn read(lookup: impl Fn(&str) -> Option<String>) -> Option<Self> {
        let given = |name: &str| lookup(name).filter(|value| !value.is_empty());
        Some(Self {
            socket: given(LENT_TOOLS_SOCKET_VARIABLE)?.into(),
            pass: given(LENT_TOOLS_PASS_VARIABLE)?,
        })
    }

    pub async fn ask(&self, operation: &str, arguments: Value) -> Result<Value, LentToolsFailure> {
        let connection = tokio::net::UnixStream::connect(&self.socket)
            .await
            .map_err(|_| LentToolsFailure::Unreachable)?;
        ask_lent_tools(connection, &self.pass, operation, arguments).await
    }
}
