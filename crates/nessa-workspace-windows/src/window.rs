use nessa_conversation_core::ConversationId;
use nessa_types::app_identity::{AppViewId, ExtensionAppId};

pub const MAX_WINDOW_COLUMNS: usize = 8;
pub const MAX_COLUMN_PANES: usize = 8;
pub const MAX_WIDGET_ID_BYTES: usize = 256;
pub const MAX_PANEL_TABS: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowArrangement {
    Columns,
    Sidebar,
}

impl WindowArrangement {
    pub fn name(self) -> &'static str {
        match self {
            Self::Columns => "columns",
            Self::Sidebar => "sidebar",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WidgetRef {
    plugin: String,
    id: String,
}

impl WidgetRef {
    pub fn new(plugin: String, id: String) -> Result<Self, WindowRefusal> {
        for part in [&plugin, &id] {
            if part.is_empty() || part.len() > MAX_WIDGET_ID_BYTES {
                return Err(WindowRefusal::Widget);
            }
        }
        Ok(Self { plugin, id })
    }
    pub fn plugin(&self) -> &str {
        &self.plugin
    }
    pub fn id(&self) -> &str {
        &self.id
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppViewRef {
    app: ExtensionAppId,
    view: AppViewId,
}

impl AppViewRef {
    pub fn new(app: ExtensionAppId, view: AppViewId) -> Self {
        Self { app, view }
    }
    pub fn app(&self) -> &str {
        self.app.as_str()
    }
    pub fn view(&self) -> &str {
        self.view.as_str()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WindowShowing {
    Panes,
    Agents,
    Widget(WidgetRef),
}

impl WindowShowing {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Panes => "panes",
            Self::Agents => "agents",
            Self::Widget(_) => "widget",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PaneContent {
    Conversation(ConversationId),
    Draft,
    Widget(WidgetRef),
    Terminal,
    App(AppViewRef),
}

impl PaneContent {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Conversation(_) => "conversation",
            Self::Draft => "draft",
            Self::Widget(_) => "widget",
            Self::Terminal => "terminal",
            Self::App(_) => "app",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowPane {
    height_percent: u8,
    focused: bool,
    content: PaneContent,
}

impl WindowPane {
    pub fn new(
        height_percent: u64,
        focused: bool,
        content: PaneContent,
    ) -> Result<Self, WindowRefusal> {
        Ok(Self {
            height_percent: percent(height_percent)?,
            focused,
            content,
        })
    }
    pub fn content(&self) -> &PaneContent {
        &self.content
    }
    pub fn focused(&self) -> bool {
        self.focused
    }
    pub fn height_percent(&self) -> u8 {
        self.height_percent
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowColumn {
    width_percent: u8,
    panes: Vec<WindowPane>,
}

impl WindowColumn {
    pub fn new(width_percent: u64, panes: Vec<WindowPane>) -> Result<Self, WindowRefusal> {
        if panes.is_empty() || panes.len() > MAX_COLUMN_PANES {
            return Err(WindowRefusal::Shape);
        }
        Ok(Self {
            width_percent: percent(width_percent)?,
            panes,
        })
    }
    pub fn width_percent(&self) -> u8 {
        self.width_percent
    }
    pub fn panes(&self) -> &[WindowPane] {
        &self.panes
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowPanel {
    open: bool,
    tabs: Vec<WidgetRef>,
    front: Option<WidgetRef>,
}

impl WindowPanel {
    pub fn new(
        open: bool,
        tabs: Vec<WidgetRef>,
        front: Option<WidgetRef>,
    ) -> Result<Self, WindowRefusal> {
        if tabs.len() > MAX_PANEL_TABS {
            return Err(WindowRefusal::Panel);
        }
        if tabs
            .iter()
            .enumerate()
            .any(|(index, tab)| tabs[..index].contains(tab))
        {
            return Err(WindowRefusal::Panel);
        }
        let front_is_a_tab = match &front {
            None => tabs.is_empty(),
            Some(front) => tabs.contains(front),
        };
        if !front_is_a_tab {
            return Err(WindowRefusal::Panel);
        }
        Ok(Self { open, tabs, front })
    }

    pub fn open(&self) -> bool {
        self.open
    }

    pub fn tabs(&self) -> &[WidgetRef] {
        &self.tabs
    }

    pub fn front(&self) -> Option<&WidgetRef> {
        self.front.as_ref()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowRefusal {
    Shape,
    Share,
    Focus,
    Widget,
    Panel,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkspaceWindow {
    arrangement: WindowArrangement,
    sidebar: bool,
    session_list: bool,
    showing: WindowShowing,
    panel: WindowPanel,
    columns: Vec<WindowColumn>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PanePlace<'a> {
    pub number: usize,
    pub column: usize,
    pub row: usize,
    pub position: String,
    pub column_width_percent: u8,
    pub pane: &'a WindowPane,
}

impl WorkspaceWindow {
    pub fn new(
        arrangement: WindowArrangement,
        sidebar: bool,
        session_list: bool,
        showing: WindowShowing,
        panel: WindowPanel,
        columns: Vec<WindowColumn>,
    ) -> Result<Self, WindowRefusal> {
        if columns.is_empty() || columns.len() > MAX_WINDOW_COLUMNS {
            return Err(WindowRefusal::Shape);
        }
        let focused = columns
            .iter()
            .flat_map(|column| &column.panes)
            .filter(|pane| pane.focused)
            .count();
        if focused > 1 {
            return Err(WindowRefusal::Focus);
        }
        Ok(Self {
            arrangement,
            sidebar,
            session_list,
            showing,
            panel,
            columns,
        })
    }
    pub fn arrangement(&self) -> WindowArrangement {
        self.arrangement
    }
    pub fn sidebar(&self) -> bool {
        self.sidebar
    }
    pub fn session_list(&self) -> bool {
        self.session_list
    }
    pub fn showing(&self) -> &WindowShowing {
        &self.showing
    }
    pub fn panel(&self) -> &WindowPanel {
        &self.panel
    }
    pub fn columns(&self) -> &[WindowColumn] {
        &self.columns
    }

    pub fn places(&self) -> Vec<PanePlace<'_>> {
        let columns = self.columns.len();
        let mut number = 0;
        let mut places = Vec::new();
        for (column_index, column) in self.columns.iter().enumerate() {
            let rows = column.panes.len();
            for (row_index, pane) in column.panes.iter().enumerate() {
                number += 1;
                places.push(PanePlace {
                    number,
                    column: column_index + 1,
                    row: row_index + 1,
                    position: position(column_index, columns, row_index, rows),
                    column_width_percent: column.width_percent,
                    pane,
                });
            }
        }
        places
    }
}

fn position(column: usize, columns: usize, row: usize, rows: usize) -> String {
    let across = side(column, columns, "left", "right");
    let down = side(row, rows, "top", "bottom");
    match (down, across) {
        (None, None) => "full".into(),
        (Some(down), None) => down.into(),
        (None, Some(across)) => across.into(),
        (Some(down), Some(across)) => format!("{down} {across}"),
    }
}

fn side(
    index: usize,
    count: usize,
    first: &'static str,
    last: &'static str,
) -> Option<&'static str> {
    if count <= 1 {
        None
    } else if index == 0 {
        Some(first)
    } else if index + 1 == count {
        Some(last)
    } else {
        Some("middle")
    }
}

fn percent(value: u64) -> Result<u8, WindowRefusal> {
    u8::try_from(value)
        .ok()
        .filter(|value| *value <= 100)
        .ok_or(WindowRefusal::Share)
}

#[cfg(test)]
mod tests;
