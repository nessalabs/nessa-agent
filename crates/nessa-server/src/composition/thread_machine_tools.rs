use crate::mcp_servers::application::{BuiltInServer, WithoutTool};
use std::sync::Arc;

const CREATE_THREAD: &str = "create_thread";
const REFUSED: &str = "nobody_goes_on_here: this thread's turns run on a machine of its own, where nothing goes on after a turn. Do the work in this turn.";

pub(super) fn offered(
    thread_machine: bool,
    conversation: Arc<dyn BuiltInServer>,
    background: Arc<dyn BuiltInServer>,
) -> Vec<Arc<dyn BuiltInServer>> {
    if thread_machine {
        vec![Arc::new(WithoutTool {
            server: conversation,
            tool: CREATE_THREAD,
            refused: REFUSED,
        })]
    } else {
        vec![conversation, background]
    }
}

#[cfg(test)]
#[path = "../../tests/composition/thread_machine_tools.rs"]
mod tests;
