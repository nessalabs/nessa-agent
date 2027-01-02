mod ending;
pub mod infrastructure;
mod ports;
mod replica;

pub use ending::{Ending, EndingTeller, How, LaunchedApp, Restarts};
pub use ports::{
    AppLauncher, LinkFiles, LinkListener, LinkNetwork, LinkPorts, LinkStream, Pending,
};
pub use replica::{Applied, Replica};

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::host::GatewayStartup;
use crate::updater::{Downloaded, Release};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Nessa,
    Panel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Duty {
    Gateway,
    Updater,
    BrowserProfile,
    BrowserBridge,
    InstalledApps,
}

impl Duty {
    pub const ALL: [Duty; 5] = [
        Duty::Gateway,
        Duty::Updater,
        Duty::BrowserProfile,
        Duty::BrowserBridge,
        Duty::InstalledApps,
    ];

    pub fn owner(self) -> Role {
        match self {
            Duty::Gateway
            | Duty::Updater
            | Duty::BrowserProfile
            | Duty::BrowserBridge
            | Duty::InstalledApps => Role::Nessa,
        }
    }
}

impl Role {
    pub fn name(self) -> &'static str {
        match self {
            Role::Nessa => "Nessa",
            Role::Panel => "Nessa Panel",
        }
    }

    pub fn owns(self, duty: Duty) -> bool {
        duty.owner() == self
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NessaState {
    pub above_setup: bool,
    pub update: Option<Release>,
    pub gateway: GatewayStartup,
    pub setups_recorded: u64,
    pub installing: bool,
}

pub const MAX_LINE: u64 = 64 * 1024;

impl NessaState {
    pub fn fitted(mut self) -> Self {
        let fits = |state: &NessaState| {
            serde_json::to_vec(&ToPanel::State {
                state: state.clone(),
            })
            .is_ok_and(|line| (line.len() as u64) < MAX_LINE)
        };
        if !fits(&self) {
            if let Some(update) = self.update.as_mut() {
                update.notes = None;
            }
        }
        self
    }

    pub fn unconnected() -> Self {
        Self {
            above_setup: false,
            update: None,
            gateway: GatewayStartup::Unmanaged { revision: 0 },
            setups_recorded: 0,
            installing: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrayRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum PanelAsk {
    Show,
    TrayRect,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum PanelAnswer {
    Shown { error: Option<String> },
    TrayRect { rect: Option<TrayRect> },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ToPanel {
    State { state: NessaState },
    Ask { id: u64, ask: PanelAsk },
    UpdateProgress { progress: Downloaded },
    UpdateFailed { reason: String },
    Leave { why: RelaunchWhy },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ToNessa {
    OpenWindow,
    RestartSetup,
    Summoned { showing: bool },
    InstallUpdate { version: String },
    RetryGateway,
    Relaunch { why: RelaunchWhy, showing: bool },
    Stays,
    Answer { id: u64, answer: PanelAnswer },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RelaunchWhy {
    PersonAsked,
    NessaDidNotStartIt,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LeaveWhy {
    AnotherGateway,
    ReplacedOnDisk,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Build {
    pub length: u64,
    pub modified_seconds: u64,
    pub modified_nanos: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Hello {
    pub nonce: String,
    pub panel: Build,
    pub came_with: Option<Build>,
    pub nessa: Peer,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Challenge {
    pub proof: String,
    pub nonce: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Proof {
    pub proof: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Peer {
    pub version: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gateway_home: Option<String>,
    pub session: u64,
    #[serde(default)]
    pub process: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Welcome {
    Accepted,
    Leaving { why: LeaveWhy, showing: bool },
    OtherVersion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Greeting {
    Accept,
    Leave(LeaveWhy),
    OtherVersion,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkFile {
    pub port: u16,
    pub token: String,
}

pub const LINK_FILE: &str = "panel-link.json";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartedBy {
    Anyone,
    Process(u32),
}

impl StartedBy {
    pub fn is_other_than(self, nessa: u32) -> bool {
        match self {
            StartedBy::Anyone => false,
            StartedBy::Process(parent) => parent != nessa,
        }
    }
}

pub fn greet(own: Build, gateway_home: Option<&str>, hello: &Hello) -> Greeting {
    if hello.nessa.gateway_home.as_deref() != gateway_home {
        Greeting::Leave(LeaveWhy::AnotherGateway)
    } else if hello.came_with == Some(own) {
        Greeting::Accept
    } else if hello.panel != own {
        Greeting::Leave(LeaveWhy::ReplacedOnDisk)
    } else {
        Greeting::OtherVersion
    }
}

pub fn proof(token: &str, by: Role, nonce: &str) -> String {
    use sha2::{Digest, Sha256};
    let by = match by {
        Role::Nessa => "nessa",
        Role::Panel => "panel",
    };
    Sha256::new()
        .chain_update(token.as_bytes())
        .chain_update([0])
        .chain_update(by.as_bytes())
        .chain_update([0])
        .chain_update(nonce.as_bytes())
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub fn proven(token: &str, by: Role, nonce: &str, offered: &str) -> bool {
    same_token(&proof(token, by, nonce), offered)
}

fn same_token(expected: &str, offered: &str) -> bool {
    expected.len() == offered.len()
        && expected
            .bytes()
            .zip(offered.bytes())
            .fold(0u8, |differs, (left, right)| differs | (left ^ right))
            == 0
}

pub const OPENED_BY_MACOS: &str = "NESSA_OPENED_BY_MACOS";

pub const LAUNCHED_BY_NESSA: &str = "--nessa=launched";
pub const BACK_AFTER_A_CRASH: &str = "--nessa=back-after-a-crash";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Launch {
    Plain,
    ByNessa,
    AfterACrash,
}

impl Launch {
    pub fn argument(self) -> Option<&'static str> {
        match self {
            Launch::Plain => None,
            Launch::ByNessa => Some(LAUNCHED_BY_NESSA),
            Launch::AfterACrash => Some(BACK_AFTER_A_CRASH),
        }
    }
}

pub fn read_arguments(role: Role, arguments: &[String]) -> Result<Launch, String> {
    match (role, arguments) {
        (_, []) => Ok(Launch::Plain),
        (Role::Panel, [only]) if only == LAUNCHED_BY_NESSA => Ok(Launch::ByNessa),
        (Role::Panel, [only]) if only == BACK_AFTER_A_CRASH => Ok(Launch::AfterACrash),
        (_, [first, ..]) => Err(format!("unexpected argument {first:?}")),
    }
}

#[cfg(any(target_os = "macos", test))]
pub fn opens_again(answers_for_children: bool, is_first_try: bool, is_in_a_terminal: bool) -> bool {
    !answers_for_children && is_first_try && !is_in_a_terminal
}

pub fn bundle_macos_opens(executable: &Path, to: Role) -> Option<PathBuf> {
    match to {
        Role::Nessa => nessa_bundle(executable, Role::Nessa),
        Role::Panel => None,
    }
}

pub fn nessa_bundle(own: &Path, role: Role) -> Option<PathBuf> {
    mac_contents(&nessa_folder(own, role)?)?
        .parent()
        .filter(|bundle| bundle.extension().is_some_and(|kind| kind == "app"))
        .map(Path::to_path_buf)
}

#[cfg(any(target_os = "macos", test))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lineage {
    pub own: u32,
    pub parent: u32,
    pub responsible: Option<u32>,
}

#[cfg(any(target_os = "macos", test))]
impl Lineage {
    pub fn counts_as_nessa(self, role: Role, launch: Launch) -> bool {
        let (may_count, nessa) = match role {
            Role::Nessa => (true, self.own),
            Role::Panel => (launch != Launch::Plain, self.parent),
        };
        may_count
            && self
                .responsible
                .is_none_or(|responsible| responsible == nessa)
    }
}

pub const PANEL_IDENTIFIER_SUFFIX: &str = ".panel";

pub fn shared_identifier(identifier: &str) -> &str {
    identifier
        .strip_suffix(PANEL_IDENTIFIER_SUFFIX)
        .unwrap_or(identifier)
}

pub const PANEL_BUNDLE: &str = "Nessa Panel.app";
pub const PANEL_BUNDLE_EXECUTABLE: &str = "Nessa Panel";
pub const PANEL_BINARY: &str = "nessa-panel";
pub const NESSA_BUNDLE_EXECUTABLE: &str = "Nessa";
pub const NESSA_BINARY: &str = "nessa-app";

pub fn other_executables(own: &Path, to: Role) -> Vec<PathBuf> {
    let Some(directory) = own.parent() else {
        return Vec::new();
    };
    let suffix = std::env::consts::EXE_SUFFIX;
    match (to, mac_contents(directory)) {
        (Role::Panel, Some(contents)) => vec![contents
            .join("Library/LoginItems")
            .join(PANEL_BUNDLE)
            .join("Contents/MacOS")
            .join(PANEL_BUNDLE_EXECUTABLE)],
        (Role::Panel, None) => vec![directory.join(format!("{PANEL_BINARY}{suffix}"))],
        (Role::Nessa, Some(contents)) => enclosing_contents(contents)
            .map(|outer| vec![outer.join("MacOS").join(NESSA_BUNDLE_EXECUTABLE)])
            .unwrap_or_default(),
        (Role::Nessa, None) => vec![
            directory.join(format!("{NESSA_BUNDLE_EXECUTABLE}{suffix}")),
            directory.join(format!("{NESSA_BINARY}{suffix}")),
        ],
    }
}

#[derive(Clone, Debug)]
pub struct NessaPlace {
    pub resources: Result<PathBuf, String>,
    pub folder: Option<PathBuf>,
}

pub fn nessa_folder(own: &Path, role: Role) -> Option<PathBuf> {
    match role {
        Role::Nessa => own.parent().map(Path::to_path_buf),
        Role::Panel => other_executables(own, Role::Nessa)
            .first()
            .and_then(|nessa| nessa.parent())
            .map(Path::to_path_buf),
    }
}

pub fn shared_resources(own: Option<&Path>, nessa_resources: PathBuf) -> PathBuf {
    own.and_then(Path::parent)
        .and_then(mac_contents)
        .and_then(enclosing_contents)
        .map(|outer| outer.join("Resources"))
        .unwrap_or(nessa_resources)
}

fn enclosing_contents(contents: &Path) -> Option<&Path> {
    contents
        .parent()
        .filter(|bundle| bundle.file_name().is_some_and(|name| name == PANEL_BUNDLE))
        .and_then(Path::parent)
        .filter(|items| items.ends_with("Library/LoginItems"))
        .and_then(Path::parent)
        .and_then(Path::parent)
}

fn mac_contents(directory: &Path) -> Option<&Path> {
    (directory.file_name()? == "MacOS")
        .then(|| directory.parent())
        .flatten()
        .filter(|contents| contents.file_name().is_some_and(|name| name == "Contents"))
}

#[cfg(test)]
#[path = "../../tests/app_link/app_link.rs"]
mod tests;
