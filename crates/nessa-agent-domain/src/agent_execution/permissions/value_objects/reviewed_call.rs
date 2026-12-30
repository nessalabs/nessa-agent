use crate::agent_execution::tools::{McpTool, ToolKind};
use std::path::PathBuf;

/// Where the files of a call really are, once links are followed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RealPlaces {
    /// The project folder the session runs in.
    pub project: PathBuf,
    /// Where the call's files are, as far as they could be read.
    pub files: Vec<PathBuf>,
    /// Whether that is every place the call touches. A rule that denies needs
    /// one place; a rule that allows needs them all.
    pub all: bool,
}

/// The call a review is about, as the agent announced it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReviewedCall {
    /// The name the review shows.
    pub name: String,
    /// Whether that name is one tool's, rather than only a kind of tool.
    pub names_a_tool: bool,
    /// The kind of work the agent said the call is.
    pub kind: Option<ToolKind>,
    /// The arguments the review carries.
    pub arguments_json: String,
    /// The files the call names, as it wrote them.
    pub files: Vec<String>,
    /// The server and tool, when the agent marked the call as one on a server.
    pub mcp: Option<McpTool>,
    /// Whether a server the session was opened with wins over the agent's own
    /// server of the same name, so that `mcp` can be taken for Nessa's.
    pub session_servers_win: bool,
    /// Absent when a place could not be read.
    pub places: Option<RealPlaces>,
}

impl ReviewedCall {
    /// A call to the tool `name`, on no known server and naming no known place.
    pub fn named(name: impl Into<String>, arguments_json: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            names_a_tool: true,
            kind: None,
            arguments_json: arguments_json.into(),
            files: Vec::new(),
            mcp: None,
            session_servers_win: false,
            places: None,
        }
    }
}

/// What a saved rule is asked about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleSubject<'a> {
    /// A call the agent asked about.
    Call(&'a ReviewedCall),
    /// A browser tool on one site.
    Site {
        /// The browser tool.
        tool: &'a str,
        /// The site's host.
        site: &'a str,
    },
}

impl<'a> RuleSubject<'a> {
    /// The browser `tool` on `site`.
    pub fn on_site(tool: &'a str, site: &'a str) -> Self {
        Self::Site { tool, site }
    }

    /// The name the tool was asked about by.
    pub fn tool(self) -> &'a str {
        match self {
            Self::Call(call) => &call.name,
            Self::Site { tool, .. } => tool,
        }
    }
}

/// The words of the choices that would be saved. Absent when that one can't be.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LastingChoices {
    /// The choice to always allow.
    pub always: Option<String>,
    /// The choice to never allow.
    pub never: Option<String>,
}
