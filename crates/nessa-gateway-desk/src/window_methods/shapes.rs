use nessa_protocol::product::generated::{
    WorkspaceAppView, WorkspaceArrangement, WorkspaceColumn, WorkspacePane, WorkspacePaneItem,
    WorkspacePaneKind, WorkspacePanel, WorkspaceShowing, WorkspaceWidget,
    WorkspaceWindow as WireWindow,
};
use nessa_session_view::domain::ConversationId;
use nessa_types::app_identity::{AppViewId, ExtensionAppId};
use nessa_windows_core::{
    AppViewRef, PaneContent, WidgetRef, WindowArrangement, WindowColumn, WindowPane, WindowPanel,
    WindowRefusal, WindowShowing, WorkspaceWindow,
};

pub(super) fn window_to_wire(window: &WorkspaceWindow) -> WireWindow {
    let (showing, widget) = match window.showing() {
        WindowShowing::Panes => (WorkspaceShowing::Panes, None),
        WindowShowing::Agents => (WorkspaceShowing::Agents, None),
        WindowShowing::Widget(shown) => (WorkspaceShowing::Widget, Some(widget_to_wire(shown))),
    };
    let panel = window.panel();
    WireWindow {
        arrangement: match window.arrangement() {
            WindowArrangement::Columns => WorkspaceArrangement::Columns,
            WindowArrangement::Sidebar => WorkspaceArrangement::Sidebar,
        },
        sidebar: window.sidebar(),
        session_list: window.session_list(),
        showing,
        widget,
        panel: WorkspacePanel {
            open: panel.open(),
            tabs: panel.tabs().iter().map(widget_to_wire).collect(),
            front: panel.front().map(widget_to_wire),
        },
        columns: window
            .columns()
            .iter()
            .map(|column| WorkspaceColumn {
                width_percent: column.width_percent().into(),
                panes: column
                    .panes()
                    .iter()
                    .map(|pane| WorkspacePane {
                        height_percent: pane.height_percent().into(),
                        focused: pane.focused(),
                        item: wire_item(pane.content()),
                    })
                    .collect(),
            })
            .collect(),
    }
}

pub(super) fn widget_to_wire(widget: &WidgetRef) -> WorkspaceWidget {
    WorkspaceWidget {
        plugin: widget.plugin().to_owned(),
        id: widget.id().to_owned(),
    }
}

fn wire_item(content: &PaneContent) -> WorkspacePaneItem {
    let mut item = WorkspacePaneItem {
        kind: WorkspacePaneKind::Draft,
        conversation_id: None,
        widget: None,
        app: None,
    };
    match content {
        PaneContent::Draft => {}
        PaneContent::Terminal => item.kind = WorkspacePaneKind::Terminal,
        PaneContent::Conversation(id) => {
            item.kind = WorkspacePaneKind::Conversation;
            item.conversation_id = Some(id.to_string());
        }
        PaneContent::Widget(shown) => {
            item.kind = WorkspacePaneKind::Widget;
            item.widget = Some(widget_to_wire(shown));
        }
        PaneContent::App(shown) => {
            item.kind = WorkspacePaneKind::App;
            item.app = Some(WorkspaceAppView {
                app_id: shown.app().to_owned(),
                view: shown.view().to_owned(),
            });
        }
    }
    item
}

pub(super) fn window_from_wire(wire: WireWindow) -> Result<WorkspaceWindow, WindowRefusal> {
    let showing = match (wire.showing, wire.widget) {
        (WorkspaceShowing::Panes, None) => WindowShowing::Panes,
        (WorkspaceShowing::Agents, None) => WindowShowing::Agents,
        (WorkspaceShowing::Widget, Some(widget)) => {
            WindowShowing::Widget(widget_from_wire(widget)?)
        }
        _ => return Err(WindowRefusal::Widget),
    };
    let columns = wire
        .columns
        .into_iter()
        .map(|column| {
            let panes = column
                .panes
                .into_iter()
                .map(|pane| WindowPane::new(pane.height_percent, pane.focused, content(pane.item)?))
                .collect::<Result<Vec<_>, _>>()?;
            WindowColumn::new(column.width_percent, panes)
        })
        .collect::<Result<Vec<_>, _>>()?;
    WorkspaceWindow::new(
        match wire.arrangement {
            WorkspaceArrangement::Columns => WindowArrangement::Columns,
            WorkspaceArrangement::Sidebar => WindowArrangement::Sidebar,
        },
        wire.sidebar,
        wire.session_list,
        showing,
        panel(wire.panel)?,
        columns,
    )
}

fn panel(wire: WorkspacePanel) -> Result<WindowPanel, WindowRefusal> {
    let tabs = wire
        .tabs
        .into_iter()
        .map(widget_from_wire)
        .collect::<Result<Vec<_>, _>>()?;
    let front = wire.front.map(widget_from_wire).transpose()?;
    WindowPanel::new(wire.open, tabs, front)
}

fn content(item: WorkspacePaneItem) -> Result<PaneContent, WindowRefusal> {
    match (item.kind, item.conversation_id, item.widget, item.app) {
        (WorkspacePaneKind::Conversation, Some(id), None, None) => ConversationId::new(&id)
            .map(PaneContent::Conversation)
            .map_err(|_| WindowRefusal::Shape),
        (WorkspacePaneKind::Draft, None, None, None) => Ok(PaneContent::Draft),
        (WorkspacePaneKind::Terminal, None, None, None) => Ok(PaneContent::Terminal),
        (WorkspacePaneKind::Widget, None, Some(widget), None) => {
            Ok(PaneContent::Widget(widget_from_wire(widget)?))
        }
        (WorkspacePaneKind::App, None, None, Some(shown)) => {
            let app = ExtensionAppId::new(shown.app_id).map_err(|_| WindowRefusal::Shape)?;
            let view = AppViewId::new(shown.view).map_err(|_| WindowRefusal::Shape)?;
            Ok(PaneContent::App(AppViewRef::new(app, view)))
        }
        _ => Err(WindowRefusal::Shape),
    }
}

pub(super) fn widget_from_wire(widget: WorkspaceWidget) -> Result<WidgetRef, WindowRefusal> {
    WidgetRef::new(widget.plugin, widget.id)
}
