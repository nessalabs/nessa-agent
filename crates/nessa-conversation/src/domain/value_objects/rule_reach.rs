use super::super::Site;
use nessa_agent_domain::agent_execution::permissions::{CallPlaces, PermissionEffect};
use nessa_types::hidden_text::hidden_character;
use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};

pub const MAX_TARGET_BYTES: usize = 1024;
pub const MAX_TOOL_BYTES: usize = 256;
const LEAST_FOLDER_DEPTH: usize = 3;

const OWN_SHELL: (Option<&str>, &str) = (Some("nessa"), "shell");
pub const WEB_SEARCH: &str = "WebSearch";

const COMMANDS: [&str; 6] = [
    "bash",
    "shell",
    "exec_command",
    "local_shell",
    "run",
    "execute",
];
const READERS: [&str; 4] = ["read", "view", "read_file", "notebookread"];
const CHANGERS: [&str; 9] = [
    "edit",
    "multiedit",
    "write",
    "write_file",
    "notebookedit",
    "patch",
    "apply_patch",
    "delete",
    "move",
];
const SEARCHERS: [&str; 4] = ["glob", "grep", "ls", "search"];
const FETCHERS: [&str; 3] = ["webfetch", "fetch", "web_fetch"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CallKind {
    Command,
    Read,
    Change,
    Search,
    Files,
    Page,
    Tool,
}

impl CallKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Command => "command",
            Self::Read => "read",
            Self::Change => "change",
            Self::Search => "search",
            Self::Files => "files",
            Self::Page => "page",
            Self::Tool => "tool",
        }
    }

    pub fn of_tool(name: &str) -> Self {
        let (server, tool) = server_and_tool(name);
        if server.is_some() {
            return Self::Tool;
        }
        let tool = tool.to_ascii_lowercase();
        let named = |names: &[&str]| names.contains(&tool.as_str());
        if named(&COMMANDS) {
            Self::Command
        } else if named(&READERS) {
            Self::Read
        } else if named(&CHANGERS) {
            Self::Change
        } else if named(&SEARCHERS) {
            Self::Search
        } else if named(&FETCHERS) {
            Self::Page
        } else {
            Self::Tool
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum RuleReach {
    Tool,
    Command(String),
    Reading(String),
    Changes(String),
    Site(String),
}

impl RuleReach {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Tool => "tool",
            Self::Command(_) => "command",
            Self::Reading(_) => "reading",
            Self::Changes(_) => "changes",
            Self::Site(_) => "site",
        }
    }

    pub fn target(&self) -> &str {
        match self {
            Self::Tool => "",
            Self::Command(target)
            | Self::Reading(target)
            | Self::Changes(target)
            | Self::Site(target) => target,
        }
    }

    pub fn saved_under<'a>(&self, tool: &'a str) -> &'a str {
        match self {
            Self::Tool | Self::Site(_) => tool,
            Self::Command(_) | Self::Reading(_) | Self::Changes(_) => self.name(),
        }
    }

    pub fn stored(name: &str, target: &str) -> Option<Self> {
        if name == "tool" {
            return target.is_empty().then_some(Self::Tool);
        }
        let target = bounded(target.to_owned())?;
        match name {
            "command" => Some(Self::Command(target)),
            "reading" if Path::new(&target).has_root() => Some(Self::Reading(target)),
            "changes" if Path::new(&target).has_root() => Some(Self::Changes(target)),
            "site" => Site::parse(&target).map(|site| Self::Site(site.as_str().to_owned())),
            _ => None,
        }
    }

    pub fn kind_on(&self, tool: &str) -> CallKind {
        match (self, CallKind::of_tool(tool)) {
            (Self::Site(_), CallKind::Tool) => CallKind::Page,
            (_, kind) => kind,
        }
    }

    pub fn pushes(&self) -> bool {
        matches!(self, Self::Command(command) if mentions_push(command))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CallFacts {
    pub kind: CallKind,
    pub command: Option<String>,
    pub plain: bool,
    pub places: Option<CallPlaces>,
    pub site: Option<Site>,
    pub host: Option<Site>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CallReach {
    tool: String,
    kind: CallKind,
    command: Option<String>,
    plain: bool,
    folders: Vec<String>,
    under: Vec<String>,
    touched: Vec<String>,
    offered: Option<(String, String)>,
    site: Option<String>,
    host: Option<String>,
}

impl CallReach {
    pub fn of(tool: String, call: CallFacts) -> Self {
        let mut reach = Self {
            tool,
            kind: call.kind,
            command: call.command,
            plain: call.plain,
            folders: Vec::new(),
            under: Vec::new(),
            touched: Vec::new(),
            offered: None,
            site: call.site.map(|site| site.as_str().to_owned()),
            host: call.host.map(|host| host.as_str().to_owned()),
        };
        if let Some(places) = call.places {
            let under = places.any().iter().flat_map(|place| place.ancestors());
            reach.under = texts(&under.map(Path::to_owned).collect::<BTreeSet<_>>());
            reach.touched = texts(places.any());
            let every = places.every().filter(|_| call.kind != CallKind::Search);
            if let Some(every) = every {
                let folders = shared(every);
                reach.offered = offered_folder(&folders, places.project());
                reach.folders = texts(&folders);
            }
        }
        reach
    }

    pub fn on_site(tool: &str, site: &Site) -> Self {
        Self {
            tool: tool.to_owned(),
            kind: CallKind::Page,
            command: None,
            plain: false,
            folders: Vec::new(),
            under: Vec::new(),
            touched: Vec::new(),
            offered: None,
            site: Some(site.as_str().to_owned()),
            host: Some(site.as_str().to_owned()),
        }
    }

    pub fn tool(&self) -> &str {
        &self.tool
    }

    pub fn kind(&self) -> CallKind {
        self.kind
    }

    pub fn command(&self) -> Option<&str> {
        self.command.as_deref()
    }

    pub fn plain(&self) -> bool {
        self.plain
    }

    pub fn folders(&self) -> &[String] {
        &self.folders
    }

    pub fn under(&self) -> &[String] {
        &self.under
    }

    pub fn touched(&self) -> &[String] {
        &self.touched
    }

    pub fn site(&self) -> Option<&str> {
        self.site.as_deref()
    }

    pub fn host(&self) -> Option<&str> {
        self.host.as_deref()
    }

    pub fn narrowest(&self) -> Option<RuleReach> {
        let folder = || self.offered.as_ref().map(|(folder, _)| folder.clone());
        match self.kind {
            CallKind::Command => self
                .command
                .clone()
                .filter(|_| self.plain)
                .and_then(bounded)
                .map(RuleReach::Command),
            CallKind::Read => folder().map(RuleReach::Reading),
            CallKind::Change => folder().map(RuleReach::Changes),
            CallKind::Page => self.site.clone().map(RuleReach::Site),
            CallKind::Search | CallKind::Files => None,
            CallKind::Tool => self.plain.then_some(RuleReach::Tool),
        }
    }

    pub fn words(&self, effect: PermissionEffect) -> Option<String> {
        let verb = match effect {
            PermissionEffect::Allow => "Always allow",
            PermissionEffect::Deny => "Never allow",
        };
        let folder = self.offered.as_ref().map(|(_, name)| name.as_str());
        Some(match self.narrowest()? {
            RuleReach::Tool if self.tool == WEB_SEARCH => format!("{verb} searching the web"),
            RuleReach::Tool => {
                let (server, tool) = shown_names(&self.tool)?;
                format!("{verb} {tool} in {server}")
            }
            RuleReach::Command(_) => format!("{verb} this command"),
            RuleReach::Site(_) => format!("{verb} fetching this site"),
            RuleReach::Reading(_) => format!("{verb} reading in {}", folder?),
            RuleReach::Changes(_) => format!("{verb} changes in {}", folder?),
        })
    }
}

pub fn server_and_tool(name: &str) -> (Option<&str>, &str) {
    if let Some((server, tool)) = name
        .strip_prefix("mcp__")
        .and_then(|rest| rest.split_once("__"))
    {
        return (Some(server), tool);
    }
    match name
        .strip_prefix("mcp.")
        .unwrap_or(name)
        .split_once(['.', '/'])
    {
        Some((server, tool)) => (Some(server), tool),
        None => (None, name),
    }
}

pub fn one_name(server: Option<&str>, tool: &str) -> String {
    match server {
        Some(server) => format!("mcp__{server}__{tool}"),
        None => tool.to_owned(),
    }
}

pub fn said_by_one_name(server: Option<&str>, tool: &str) -> bool {
    let name = one_name(server, tool);
    name.len() <= MAX_TOOL_BYTES && server_and_tool(&name) == (server, tool)
}

pub fn runs_on_its_own(name: &str) -> bool {
    let (server, tool) = server_and_tool(name);
    !server.is_some_and(own_server) || (server, tool) == OWN_SHELL
}

pub fn own_server(server: &str) -> bool {
    server == "nessa" || server.starts_with("nessa-")
}

fn shown_names(name: &str) -> Option<(&str, &str)> {
    let (server, tool) = server_and_tool(name);
    let hidden = name.chars().any(hidden_character) || server.is_some_and(own_server);
    (!hidden).then_some((server.unwrap_or("this project"), tool))
}

fn bounded(text: String) -> Option<String> {
    (!text.trim().is_empty() && text.len() <= MAX_TARGET_BYTES).then_some(text)
}

fn mentions_push(command: &str) -> bool {
    let command = command.to_ascii_lowercase();
    let mentions = |word: &str| {
        command
            .split(|character: char| !character.is_ascii_alphanumeric())
            .any(|each| each == word)
    };
    mentions("git") && mentions("push")
}

fn dotted(name: Option<&OsStr>) -> bool {
    name.and_then(OsStr::to_str)
        .is_none_or(|name| name.starts_with('.'))
}

fn open_folders(file: &Path) -> Vec<PathBuf> {
    let mut folders = Vec::new();
    let mut here = file;
    while let Some(parent) = here.parent().filter(|_| !dotted(here.file_name())) {
        folders.push(parent.to_owned());
        here = parent;
    }
    folders
}

fn shared(files: &[PathBuf]) -> Vec<PathBuf> {
    let mut each = files.iter().map(|file| open_folders(file));
    let first = each.next().unwrap_or_default();
    each.fold(first, |kept, folders| {
        kept.into_iter()
            .filter(|folder| folders.contains(folder))
            .collect()
    })
}

fn offered_folder(folders: &[PathBuf], project: &Path) -> Option<(String, String)> {
    if folders.iter().any(|folder| folder == project) {
        return Some((bounded(text_of(project)?)?, "this project".to_owned()));
    }
    let folder = folders.first()?;
    let names: Vec<&OsStr> = folder
        .components()
        .filter_map(|part| match part {
            Component::Normal(name) => Some(name),
            _ => None,
        })
        .collect();
    if names.len() < LEAST_FOLDER_DEPTH
        || names.iter().any(|name| dotted(Some(name)))
        || project.starts_with(folder)
    {
        return None;
    }
    let name = names[names.len() - 2..].iter().map(|name| name.to_str());
    let name = name.collect::<Option<Vec<_>>>()?.join("/");
    if name.chars().any(hidden_character) {
        return None;
    }
    Some((bounded(text_of(folder)?)?, name))
}

fn texts<'a>(folders: impl IntoIterator<Item = &'a PathBuf>) -> Vec<String> {
    folders
        .into_iter()
        .filter_map(|folder| text_of(folder))
        .collect()
}

fn text_of(path: &Path) -> Option<String> {
    path.to_str().map(str::to_owned)
}
