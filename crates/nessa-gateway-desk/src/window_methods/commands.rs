use std::sync::Arc;

use nessa_gateway_frame::{ConnectionGone, Event, Tell};
use nessa_protocol::product::generated::{product_event, WorkspaceCommand};
use nessa_windows_core::WindowCommand;
use tokio::sync::mpsc;

use super::actions::action_to_wire;

pub(super) async fn tell_each(mut commands: mpsc::Receiver<WindowCommand>, tell: Arc<dyn Tell>) {
    while let Some(command) = commands.recv().await {
        if let Err(ConnectionGone) = tell.tell(event(command)).await {
            break;
        }
    }
}

fn event(command: WindowCommand) -> Event {
    let command = WorkspaceCommand {
        action: action_to_wire(&command.action),
        window_id: command.window_id,
        command_id: command.id,
    };
    Event {
        name: product_event::WORKSPACE_COMMAND,
        payload: serde_json::to_value(command).expect("a command is plain JSON"),
    }
}
