use super::super::Site;
use nessa_agent_domain::agent_execution::permissions::{PermissionEffect, RealPlaces};
use nessa_types::hidden_text::hidden_character;
use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};

pub const MAX_TARGET_BYTES: usize = 1024;
const LEAST_FOLDER_DEPTH: usize = 3;

const COMMANDS: [&str; 6] = [
    "bash",
    "shell",
    "exec_command",
    "local_shell",
    "run",
    "execute",
];
const READERS: [&str; 4] = ["read", "view", "read_file", "notebookread"];
const CHANGERS: [&str; 7] = [
    "edit",
    "multiedit",
    "write",
    "write_file",
    "notebookedit",
    "patch",
    "apply_patch",
];
const SEARCHERS: [&str; 4] = ["glob", "grep", "ls", "search"];
const FETCHERS: [&str; 3] = ["webfetch", "fetch", "web_fetch"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CallKind {
    Command,
    Read,
    Change,
    Search,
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
pub struct CallFacts<'a> {
    pub kind: CallKind,
    pub name: &'a str,
    pub names_a_tool: bool,
    pub command: Option<String>,
    pub plain: bool,
    pub places: Option<&'a RealPlaces>,
    pub site: Option<Site>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CallReach {
    kind: CallKind,
    tool_names: Option<(String, String)>,
    named: bool,
    command: Option<String>,
    plain: bool,
    folders: Vec<String>,
    under: Vec<String>,
    offered: Option<(String, String)>,
    site: Option<String>,
}

impl CallReach {
    pub fn of(call: CallFacts<'_>) -> Self {
        let mut reach = Self {
            kind: call.kind,
            tool_names: shown_names(call.name),
            named: call.names_a_tool,
            command: call.command,
            plain: call.plain,
            folders: Vec::new(),
            under: Vec::new(),
            offered: None,
            site: call.site.map(|site| site.as_str().to_owned()),
        };
        if let Some(places) = call.places {
            let folders = shared(places, open_folders);
            reach.offered = offered_folder(&folders, &places.project);
            reach.folders = texts(&folders);
            reach.under = texts(&shared(places, every_folder));
        }
        reach
    }

    pub fn on_site(site: &Site) -> Self {
        Self {
            kind: CallKind::Page,
            tool_names: None,
            named: true,
            command: None,
            plain: false,
            folders: Vec::new(),
            under: Vec::new(),
            offered: None,
            site: Some(site.as_str().to_owned()),
        }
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

    pub fn site(&self) -> Option<&str> {
        self.site.as_deref()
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
            CallKind::Search => None,
            CallKind::Tool => self.named.then_some(RuleReach::Tool),
        }
    }

    pub fn words(&self, effect: PermissionEffect) -> Option<String> {
        let verb = match effect {
            PermissionEffect::Allow => "Always allow",
            PermissionEffect::Deny => "Never allow",
        };
        let folder = self.offered.as_ref().map(|(_, name)| name.as_str());
        Some(match self.narrowest()? {
            RuleReach::Tool => {
                let (server, tool) = self.tool_names.as_ref()?;
                format!("{verb} {tool} in {server}")
            }
            RuleReach::Command(_) => format!("{verb} this command"),
            RuleReach::Site(_) => format!("{verb} this site"),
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

pub fn own_server(server: &str) -> bool {
    server == "nessa" || server.starts_with("nessa-")
}

fn shown_names(name: &str) -> Option<(String, String)> {
    let (server, tool) = server_and_tool(name);
    if name.chars().any(hidden_character) || server.is_some_and(own_server) {
        return None;
    }
    let place = server.unwrap_or("this project");
    Some((place.to_owned(), tool.to_owned()))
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

fn every_folder(file: &Path) -> Vec<PathBuf> {
    file.ancestors().skip(1).map(Path::to_owned).collect()
}

fn shared(places: &RealPlaces, folders_of: fn(&Path) -> Vec<PathBuf>) -> Vec<PathBuf> {
    let mut each = places.files.iter().map(|file| folders_of(file));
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
    let name = folder.file_name()?.to_str()?;
    if name.chars().any(hidden_character) {
        return None;
    }
    Some((bounded(text_of(folder)?)?, name.to_owned()))
}

fn texts(folders: &[PathBuf]) -> Vec<String> {
    folders
        .iter()
        .filter_map(|folder| text_of(folder))
        .collect()
}

fn text_of(path: &Path) -> Option<String> {
    path.to_str().map(str::to_owned)
}
