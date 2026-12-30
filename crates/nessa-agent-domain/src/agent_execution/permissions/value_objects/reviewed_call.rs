use crate::agent_execution::tools::{McpTool, ToolKind};
use std::path::{Path, PathBuf};

/// The places on disk a call touches, once links are followed.
///
/// What denies asks for [`any`](Self::any) place; what allows asks for
/// [`every`](Self::every) one, and gets none when a part was not understood.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CallPlaces {
    project: PathBuf,
    known: Vec<PathBuf>,
    whole: bool,
}

impl CallPlaces {
    /// The places `known` of a call in `project`. `whole` says that nothing
    /// else of the call can name another.
    pub fn new(project: impl Into<PathBuf>, known: Vec<PathBuf>, whole: bool) -> Self {
        Self {
            project: project.into(),
            known,
            whole,
        }
    }

    /// The project folder the session runs in.
    pub fn project(&self) -> &Path {
        &self.project
    }

    /// The places that could be read. The call may touch more.
    pub fn any(&self) -> &[PathBuf] {
        &self.known
    }

    /// Every place the call touches, when all of it was understood.
    pub fn every(&self) -> Option<&[PathBuf]> {
        self.whole.then_some(&*self.known)
    }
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
    /// The server and tool, when the agent marked the call as one on a server.
    pub mcp: Option<McpTool>,
    /// Whether a server the session was opened with wins over the agent's own
    /// server of the same name, so that `mcp` can be taken for Nessa's.
    pub session_servers_win: bool,
    /// Absent when a place could not be read.
    pub places: Option<CallPlaces>,
}

impl ReviewedCall {
    /// A call to the tool `name`, on no known server and naming no known place.
    pub fn named(name: impl Into<String>, arguments_json: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            names_a_tool: true,
            kind: None,
            arguments_json: arguments_json.into(),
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
