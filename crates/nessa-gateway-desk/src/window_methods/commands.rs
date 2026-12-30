use std::sync::Arc;

use nessa_contract_desk::shapes::{
    ScreenAction as WireAction, ScreenActionKind, ScreenAsk, ScreenEnded, WindowAsk,
};
use nessa_gateway_frame::{ConnectionGone, Event, Tell};
use nessa_workspace_windows::{ScreenAction, ScreenTold, WindowCommand};
use tokio::sync::mpsc;

use super::actions::action_to_wire;
use super::drawing::{drawing as drawing_to_wire, marks as marks_to_wire, spot};

pub(super) async fn tell_each(mut commands: mpsc::Receiver<WindowCommand>, tell: Arc<dyn Tell>) {
    while let Some(command) = commands.recv().await {
        if let Err(ConnectionGone) = tell.tell(event(command)).await {
            break;
        }
    }
}

pub(super) async fn tell_screen(mut told: mpsc::Receiver<ScreenTold>, tell: Arc<dyn Tell>) {
    while let Some(told) = told.recv().await {
        if let Err(ConnectionGone) = tell.tell(screen_event(told)).await {
            break;
        }
    }
}

fn screen_event(told: ScreenTold) -> Event {
    let (name, payload) = match told {
        ScreenTold::Asked {
            id,
            execution,
            action,
        } => (
            nessa_contract_desk::events::WINDOW_SCREEN_ASKED,
            serde_json::to_value(ScreenAsk {
                command_id: id,
                turn_id: execution,
                action: screen_action(action),
            }),
        ),
        ScreenTold::Ended { execution, ask } => (
            nessa_contract_desk::events::WINDOW_SCREEN_ENDED,
            serde_json::to_value(ScreenEnded {
                turn_id: execution,
                ask_id: ask,
            }),
        ),
    };
    Event {
        name,
        payload: payload.expect("a screen event is plain JSON"),
    }
}

fn screen_action(action: ScreenAction) -> WireAction {
    let bare = |kind| WireAction {
        kind,
        text: None,
        reading: None,
        replace: None,
        at: None,
        copy: None,
        marks: None,
        drawing: None,
    };
    match action {
        ScreenAction::Read => bare(ScreenActionKind::Read),
        ScreenAction::Type {
            text,
            reading,
            replace,
        } => WireAction {
            text: Some(text),
            reading: Some(reading),
            replace,
            ..bare(ScreenActionKind::Type)
        },
        ScreenAction::Show {
            text,
            at,
            copy,
            marks,
            drawing,
        } => WireAction {
            text: Some(text),
            at: at.map(spot),
            copy,
            marks: marks_to_wire(marks),
            drawing: drawing.map(drawing_to_wire),
            ..bare(ScreenActionKind::Show)
        },
    }
}

fn event(command: WindowCommand) -> Event {
    let command = WindowAsk {
        action: action_to_wire(&command.action),
        window_id: command.window_id,
        command_id: command.id,
    };
    Event {
        name: nessa_contract_desk::events::WINDOW_ASKED,
        payload: serde_json::to_value(command).expect("a command is plain JSON"),
    }
}
