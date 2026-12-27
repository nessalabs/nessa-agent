use std::collections::BTreeSet;

use nessa_types::app_identity::AppViewId;
use nessa_types::hidden_text::hidden_character;

use super::lent_tool::{validate_tools, LentTool, ToolDeclaration};
use super::static_package::PackageError;

pub const MAX_VIEWS: usize = 4;
pub const MAX_VIEW_TITLE_CHARS: usize = 40;
pub const DEFAULT_VIEW_ID: &str = "main";

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum ViewPlace {
    Sidebar,
    Pane,
    NewTab,
    Focus,
}

impl ViewPlace {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sidebar => "sidebar",
            Self::Pane => "pane",
            Self::NewTab => "newTab",
            Self::Focus => "focus",
        }
    }

    fn from_declaration(value: &str) -> Option<Self> {
        match value {
            "sidebar" => Some(Self::Sidebar),
            "pane" => Some(Self::Pane),
            "newTab" => Some(Self::NewTab),
            "focus" => Some(Self::Focus),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ViewOpens {
    Here,
    Beside,
}

impl ViewOpens {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Here => "here",
            Self::Beside => "beside",
        }
    }

    fn from_declaration(value: &str) -> Option<Self> {
        match value {
            "here" => Some(Self::Here),
            "beside" => Some(Self::Beside),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AppView {
    id: AppViewId,
    title: Option<String>,
    places: Vec<ViewPlace>,
    opens: ViewOpens,
    tools: Vec<LentTool>,
}

impl AppView {
    pub fn id(&self) -> &str {
        self.id.as_str()
    }

    pub(super) fn view_id(&self) -> &AppViewId {
        &self.id
    }

    pub fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    pub fn places(&self) -> &[ViewPlace] {
        &self.places
    }

    pub fn opens(&self) -> ViewOpens {
        self.opens
    }

    pub fn tools(&self) -> &[LentTool] {
        &self.tools
    }

    fn whole_app(id: AppViewId) -> Self {
        Self {
            id,
            title: None,
            places: vec![ViewPlace::Pane],
            opens: ViewOpens::Here,
            tools: Vec::new(),
        }
    }
}

pub(crate) struct ViewDeclaration {
    pub id: String,
    pub title: String,
    pub places: Vec<String>,
    pub opens: Option<String>,
    pub tools: Option<Vec<ToolDeclaration>>,
}

pub(crate) fn validate_views(
    declared: Option<Vec<ViewDeclaration>>,
    runs_a_program: bool,
    keeps_sessions: bool,
) -> Result<Vec<AppView>, PackageError> {
    let declared = match declared {
        None if runs_a_program => return Ok(Vec::new()),
        None => {
            let id = AppViewId::new(DEFAULT_VIEW_ID).map_err(|_| PackageError::InvalidViews)?;
            return Ok(vec![AppView::whole_app(id)]);
        }
        Some(declared) => declared,
    };
    if runs_a_program || declared.is_empty() || declared.len() > MAX_VIEWS {
        return Err(PackageError::InvalidViews);
    }
    let mut ids = BTreeSet::new();
    let mut tool_names = BTreeSet::new();
    let mut in_sidebar = 0;
    let mut in_new_tab = 0;
    let mut views = Vec::with_capacity(declared.len());
    for view in declared {
        let places = places(&view.places)?;
        in_sidebar += usize::from(places.contains(&ViewPlace::Sidebar));
        in_new_tab += usize::from(places.contains(&ViewPlace::NewTab));
        let opens = match view.opens.as_deref() {
            None => ViewOpens::Here,
            Some(word) => ViewOpens::from_declaration(word).ok_or(PackageError::InvalidViews)?,
        };
        let id = AppViewId::new(view.id).map_err(|_| PackageError::InvalidViews)?;
        if !valid_title(&view.title) || !ids.insert(id.clone()) {
            return Err(PackageError::InvalidViews);
        }
        let tools = match view.tools {
            None => Vec::new(),
            Some(_) if !places.contains(&ViewPlace::Focus) => {
                return Err(PackageError::InvalidTools)
            }
            Some(tools) => validate_tools(tools, &mut tool_names)?,
        };
        views.push(AppView {
            id,
            title: Some(view.title),
            places,
            opens,
            tools,
        });
    }
    if in_sidebar > 1 || in_new_tab > in_sidebar || (in_new_tab > 0 && !keeps_sessions) {
        return Err(PackageError::InvalidViews);
    }
    Ok(views)
}

fn places(words: &[String]) -> Result<Vec<ViewPlace>, PackageError> {
    let mut places = Vec::new();
    for word in words {
        let place = ViewPlace::from_declaration(word).ok_or(PackageError::InvalidViews)?;
        if places.contains(&place) {
            return Err(PackageError::InvalidViews);
        }
        places.push(place);
    }
    if places.is_empty() {
        return Err(PackageError::InvalidViews);
    }
    Ok(places)
}

pub(super) fn valid_title(title: &str) -> bool {
    !title.is_empty()
        && title.trim() == title
        && title.chars().count() <= MAX_VIEW_TITLE_CHARS
        && !title.chars().any(hidden_character)
}
