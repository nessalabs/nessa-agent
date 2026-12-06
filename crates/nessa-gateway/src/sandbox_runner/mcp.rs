use std::{future::Future, pin::Pin};

use super::runs::McpStream;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct McpChannel {
    pub conversation: String,
    pub server: String,
}

pub type McpServing = Pin<Box<dyn Future<Output = ()> + Send>>;

pub trait SandboxMcp: Send + Sync {
    fn serve(&self, channel: McpChannel, stream: McpStream) -> McpServing;
}
