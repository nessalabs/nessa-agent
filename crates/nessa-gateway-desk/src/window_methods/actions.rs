use nessa_protocol::product::generated::{
    WorkspaceAction, WorkspaceActionKind, WorkspaceAnswerOutcome, WorkspaceArrangeAction,
    WorkspaceArrangeKind, WorkspaceCommandRefusal, WorkspaceOpenPlace, WorkspaceView,
};
use nessa_session_view::domain::ConversationId;
use nessa_windows_core::{
    OpenPlace, WindowAction, WindowAnswer, WindowCannot, WindowSide, WindowView,
};

use super::shapes::{widget_from_wire, widget_to_wire};
use super::LARGEST_WHOLE_NUMBER;

pub(super) fn answered(
    outcome: WorkspaceAnswerOutcome,
    revision: Option<u64>,
    code: Option<WorkspaceCommandRefusal>,
) -> Option<WindowAnswer> {
    if revision.is_some_and(|revision| revision > LARGEST_WHOLE_NUMBER) {
        return None;
    }
    match (outcome, revision, code) {
        (WorkspaceAnswerOutcome::Applied, Some(revision), None) => {
            Some(WindowAnswer::Applied { revision })
        }
        (WorkspaceAnswerOutcome::Unchanged, Some(revision), None) => {
            Some(WindowAnswer::Unchanged { revision })
        }
        (WorkspaceAnswerOutcome::Refused, None, Some(code)) => {
            Some(WindowAnswer::Refused(cannot(code)))
        }
        _ => None,
    }
}

fn cannot(code: WorkspaceCommandRefusal) -> WindowCannot {
    match code {
        WorkspaceCommandRefusal::ConversationNotListed => WindowCannot::ConversationNotListed,
        WorkspaceCommandRefusal::NotOnScreen => WindowCannot::NotOnScreen,
        WorkspaceCommandRefusal::TabNotFound => WindowCannot::TabNotFound,
        WorkspaceCommandRefusal::NoSessionList => WindowCannot::NoSessionList,
        WorkspaceCommandRefusal::NoChatFocused => WindowCannot::NoChatFocused,
        WorkspaceCommandRefusal::NoRoom => WindowCannot::NoRoom,
        WorkspaceCommandRefusal::Covered => WindowCannot::Covered,
    }
}

pub(super) fn arranged(wire: WorkspaceArrangeAction) -> Option<WindowAction> {
    let conversation = |id: Option<String>| id.and_then(|id| ConversationId::new(&id).ok());
    match (
        wire.kind,
        wire.open,
        wire.view,
        wire.widget,
        wire.conversation_id,
        wire.place,
    ) {
        (WorkspaceArrangeKind::Sidebar, Some(open), None, None, None, None) => {
            Some(WindowAction::Show {
                side: WindowSide::Sidebar,
                open,
            })
        }
        (WorkspaceArrangeKind::SessionList, Some(open), None, None, None, None) => {
            Some(WindowAction::Show {
                side: WindowSide::SessionList,
                open,
            })
        }
        (WorkspaceArrangeKind::Panel, Some(open), None, None, None, None) => {
            Some(WindowAction::Show {
                side: WindowSide::Panel,
                open,
            })
        }
        (WorkspaceArrangeKind::PanelTab, None, None, Some(widget), None, None) => {
            widget_from_wire(widget).ok().map(WindowAction::PanelTab)
        }
        (WorkspaceArrangeKind::Show, None, Some(view), None, None, None) => {
            Some(WindowAction::View(match view {
                WorkspaceView::Panes => WindowView::Panes,
                WorkspaceView::Agents => WindowView::Agents,
            }))
        }
        (WorkspaceArrangeKind::OpenConversation, None, None, None, id @ Some(_), place) => {
            Some(WindowAction::Open {
                conversation: conversation(id)?,
                place: match place {
                    None | Some(WorkspaceOpenPlace::Beside) => OpenPlace::Beside,
                    Some(WorkspaceOpenPlace::Right) => OpenPlace::Right,
                    Some(WorkspaceOpenPlace::Below) => OpenPlace::Below,
                    Some(WorkspaceOpenPlace::Here) => OpenPlace::Here,
                },
            })
        }
        (WorkspaceArrangeKind::FocusPane, None, None, None, id @ Some(_), None) => {
            Some(WindowAction::Focus(conversation(id)?))
        }
        _ => None,
    }
}

pub(super) fn action_to_wire(action: &WindowAction) -> WorkspaceAction {
    let mut wire = WorkspaceAction {
        kind: WorkspaceActionKind::Sidebar,
        open: None,
        view: None,
        widget: None,
        conversation_id: None,
        place: None,
    };
    match action {
        WindowAction::Show { side, open } => {
            wire.kind = match side {
                WindowSide::Sidebar => WorkspaceActionKind::Sidebar,
                WindowSide::SessionList => WorkspaceActionKind::SessionList,
                WindowSide::Panel => WorkspaceActionKind::Panel,
            };
            wire.open = Some(*open);
        }
        WindowAction::PanelTab(widget) => {
            wire.kind = WorkspaceActionKind::PanelTab;
            wire.widget = Some(widget_to_wire(widget));
        }
        WindowAction::View(view) => {
            wire.kind = WorkspaceActionKind::Show;
            wire.view = Some(match view {
                WindowView::Panes => WorkspaceView::Panes,
                WindowView::Agents => WorkspaceView::Agents,
            });
        }
        WindowAction::Open {
            conversation,
            place,
        } => {
            wire.kind = WorkspaceActionKind::OpenConversation;
            wire.conversation_id = Some(conversation.to_string());
            wire.place = Some(match place {
                OpenPlace::Beside => WorkspaceOpenPlace::Beside,
                OpenPlace::Right => WorkspaceOpenPlace::Right,
                OpenPlace::Below => WorkspaceOpenPlace::Below,
                OpenPlace::Here => WorkspaceOpenPlace::Here,
            });
        }
        WindowAction::Focus(conversation) => {
            wire.kind = WorkspaceActionKind::FocusPane;
            wire.conversation_id = Some(conversation.to_string());
        }
        WindowAction::Close(conversation) => {
            wire.kind = WorkspaceActionKind::ClosePane;
            wire.conversation_id = Some(conversation.to_string());
        }
    }
    wire
}
