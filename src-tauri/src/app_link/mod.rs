pub mod infrastructure;
mod ports;
mod replica;

pub use ports::{
    AppLauncher, LaunchedApp, LinkFiles, LinkListener, LinkNetwork, LinkPorts, LinkStream, Pending,
};
pub use replica::{Applied, Replica};

use std::ffi::OsString;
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
    Leave,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ToNessa {
    OpenWindow,
    RestartSetup,
    Summoned { showing: bool },
    InstallUpdate { version: String },
    RetryGateway,
    Relaunch,
    Answer { id: u64, answer: PanelAnswer },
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
    Leaving { showing: bool },
    OtherVersion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Greeting {
    Accept,
    Leave,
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

pub fn greet(
    own: Build,
    gateway_home: Option<&str>,
    started_by: StartedBy,
    hello: &Hello,
) -> Greeting {
    if hello.nessa.gateway_home.as_deref() != gateway_home {
        Greeting::Leave
    } else if hello.came_with == Some(own) {
        match started_by {
            StartedBy::Process(parent) if parent != hello.nessa.process => Greeting::Leave,
            StartedBy::Process(_) | StartedBy::Anyone => Greeting::Accept,
        }
    } else if hello.panel != own {
        Greeting::Leave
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

pub const LAUNCHED_BY_NESSA: &str = "--nessa=launched";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Launch {
    Plain,
    ByNessa,
}

pub fn read_arguments(role: Role, arguments: &[String]) -> Result<Launch, String> {
    match (role, arguments) {
        (_, []) => Ok(Launch::Plain),
        (Role::Panel, [only]) if only == LAUNCHED_BY_NESSA => Ok(Launch::ByNessa),
        (_, [first, ..]) => Err(format!("unexpected argument {first:?}")),
    }
}

pub fn through_launch_services(
    executable: &Path,
    to: Role,
    environment: impl Iterator<Item = (OsString, OsString)>,
) -> Option<Vec<OsString>> {
    let bundle = (to == Role::Nessa)
        .then(|| executable.parent().and_then(mac_contents)?.parent())
        .flatten()?;
    let mut arguments = vec![OsString::from("-n")];
    for (name, value) in environment {
        let is_ours = name
            .to_str()
            .is_some_and(|name| name == "HOME" || name.starts_with("NESSA_"));
        if is_ours {
            let mut set = name;
            set.push("=");
            set.push(value);
            arguments.extend([OsString::from("--env"), set]);
        }
    }
    arguments.push(bundle.as_os_str().to_owned());
    Some(arguments)
}

pub fn nessa_bundle(own: &Path, role: Role) -> Option<PathBuf> {
    mac_contents(&nessa_folder(own, role)?)?
        .parent()
        .filter(|bundle| bundle.extension().is_some_and(|kind| kind == "app"))
        .map(Path::to_path_buf)
}

#[cfg(any(target_os = "macos", test))]
const LAUNCHD: u32 = 1;

#[cfg(any(target_os = "macos", test))]
pub fn counts_as_nessa(role: Role, arguments: &[String], parent: u32) -> bool {
    match role {
        Role::Nessa => true,
        Role::Panel => read_arguments(role, arguments) == Ok(Launch::ByNessa) && parent != LAUNCHD,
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
mod tests {
    use super::*;

    fn build(length: u64) -> Build {
        Build {
            length,
            modified_seconds: 1,
            modified_nanos: 2,
        }
    }

    #[test]
    fn every_message_reads_back_as_itself() {
        let to_panel = [
            ToPanel::State {
                state: NessaState::unconnected(),
            },
            ToPanel::State {
                state: NessaState {
                    above_setup: true,
                    update: Some(Release {
                        from: "0.2.2".into(),
                        version: "0.2.3".into(),
                        notes: Some("notes".into()),
                    }),
                    gateway: GatewayStartup::Starting {
                        revision: 4,
                        step: crate::host::StartupStep::Launching,
                    },
                    setups_recorded: 2,
                    installing: true,
                },
            },
            ToPanel::Ask {
                id: 7,
                ask: PanelAsk::Show,
            },
            ToPanel::Ask {
                id: 8,
                ask: PanelAsk::TrayRect,
            },
            ToPanel::UpdateProgress {
                progress: Downloaded {
                    downloaded: 3,
                    total: Some(9),
                },
            },
            ToPanel::UpdateFailed {
                reason: "offline".into(),
            },
            ToPanel::Leave,
        ];
        for message in to_panel {
            let line = serde_json::to_string(&message).unwrap();
            assert_eq!(serde_json::from_str::<ToPanel>(&line).unwrap(), message);
        }
        let to_nessa = [
            ToNessa::OpenWindow,
            ToNessa::RestartSetup,
            ToNessa::Summoned { showing: true },
            ToNessa::Summoned { showing: false },
            ToNessa::InstallUpdate {
                version: "1.2.0".into(),
            },
            ToNessa::RetryGateway,
            ToNessa::Relaunch,
            ToNessa::Answer {
                id: 7,
                answer: PanelAnswer::Shown { error: None },
            },
            ToNessa::Answer {
                id: 8,
                answer: PanelAnswer::Shown {
                    error: Some("no window".to_owned()),
                },
            },
            ToNessa::Answer {
                id: 9,
                answer: PanelAnswer::TrayRect {
                    rect: Some(TrayRect {
                        x: 1200.0,
                        y: 0.0,
                        width: 24.0,
                        height: 24.0,
                    }),
                },
            },
            ToNessa::Answer {
                id: 10,
                answer: PanelAnswer::TrayRect { rect: None },
            },
        ];
        for message in to_nessa {
            let line = serde_json::to_string(&message).unwrap();
            assert_eq!(serde_json::from_str::<ToNessa>(&line).unwrap(), message);
        }
    }

    #[test]
    fn a_message_for_one_app_is_not_read_as_the_other_s() {
        let open = serde_json::to_string(&ToNessa::OpenWindow).unwrap();
        assert!(serde_json::from_str::<ToPanel>(&open).is_err());
        let show = serde_json::to_string(&ToPanel::Ask {
            id: 1,
            ask: PanelAsk::Show,
        })
        .unwrap();
        assert!(serde_json::from_str::<ToNessa>(&show).is_err());
    }

    #[test]
    fn the_panel_links_the_nessa_it_came_with_and_leaves_for_another_build_on_disk() {
        let hello = |on_disk, came_with: Option<u64>| Hello {
            nonce: "n".into(),
            panel: build(on_disk),
            came_with: came_with.map(build),
            nessa: Peer {
                version: "1.0".into(),
                gateway_home: None,
                session: 1,
                process: 5,
            },
        };
        assert_eq!(
            greet(build(7), None, StartedBy::Anyone, &hello(7, Some(7))),
            Greeting::Accept
        );
        assert_eq!(
            greet(build(7), None, StartedBy::Anyone, &hello(8, Some(7))),
            Greeting::Accept,
            "an old Nessa keeps its old panel after the app is replaced"
        );
        assert_eq!(
            greet(build(7), None, StartedBy::Anyone, &hello(8, Some(8))),
            Greeting::Leave,
            "a new build with the same version number is another build"
        );
        assert_eq!(
            greet(build(8), None, StartedBy::Anyone, &hello(8, Some(7))),
            Greeting::OtherVersion
        );
        assert_eq!(
            greet(build(7), None, StartedBy::Anyone, &hello(7, None)),
            Greeting::OtherVersion
        );
    }

    #[test]
    fn spec_panelapp_012_a_panel_another_process_started_leaves() {
        let hello = Hello {
            nonce: "n".into(),
            panel: build(7),
            came_with: Some(build(7)),
            nessa: Peer {
                version: "1.0".into(),
                gateway_home: None,
                session: 1,
                process: 5,
            },
        };
        for (started_by, expected) in [
            (StartedBy::Process(5), Greeting::Accept),
            (StartedBy::Process(1), Greeting::Leave),
            (StartedBy::Anyone, Greeting::Accept),
        ] {
            assert_eq!(greet(build(7), None, started_by, &hello), expected);
        }
    }

    #[test]
    fn spec_panelapp_013_a_bundled_nessa_is_opened_by_macos_and_keeps_its_surroundings() {
        let surroundings = || {
            [
                ("NESSA_DATA_DIR", "/data"),
                ("PATH", "/bin"),
                ("HOME", "/me"),
            ]
            .map(|(name, value)| (OsString::from(name), OsString::from(value)))
            .into_iter()
        };
        let nessa = Path::new("/Applications/Nessa.app/Contents/MacOS/Nessa");
        assert_eq!(
            through_launch_services(nessa, Role::Nessa, surroundings()).unwrap(),
            [
                "-n",
                "--env",
                "NESSA_DATA_DIR=/data",
                "--env",
                "HOME=/me",
                "/Applications/Nessa.app"
            ]
        );
        let panel = &other_executables(nessa, Role::Panel)[0];
        assert_eq!(
            through_launch_services(panel, Role::Panel, surroundings()),
            None
        );
        let bare = Path::new("/work/target/debug/nessa-app");
        assert_eq!(
            through_launch_services(bare, Role::Nessa, surroundings()),
            None
        );
    }

    #[test]
    fn spec_permgrant_013_the_panel_counts_as_nessa_only_under_the_nessa_that_started_it() {
        let by_nessa = [LAUNCHED_BY_NESSA.to_owned()];
        assert!(counts_as_nessa(Role::Panel, &by_nessa, 40));
        assert!(!counts_as_nessa(Role::Panel, &by_nessa, LAUNCHD));
        assert!(!counts_as_nessa(Role::Panel, &[], 40));
        assert!(counts_as_nessa(Role::Nessa, &[], LAUNCHD));
    }

    #[test]
    fn spec_permgrant_013_both_apps_hand_over_nessa() {
        let nessa = Path::new("/Applications/Nessa.app/Contents/MacOS/Nessa");
        let panel = &other_executables(nessa, Role::Panel)[0];
        let bundle = Some(PathBuf::from("/Applications/Nessa.app"));
        assert_eq!(nessa_bundle(nessa, Role::Nessa), bundle);
        assert_eq!(nessa_bundle(panel, Role::Panel), bundle);
        let bare = Path::new("/work/target/debug/nessa-panel");
        assert_eq!(nessa_bundle(bare, Role::Panel), None);
    }

    #[test]
    fn spec_gwhome_005_a_panel_of_another_gateway_home_leaves() {
        let hello = Hello {
            nonce: "n".into(),
            panel: build(7),
            came_with: Some(build(7)),
            nessa: Peer {
                version: "1.0".into(),
                gateway_home: Some("main".into()),
                session: 1,
                process: 5,
            },
        };
        assert_eq!(
            greet(build(7), Some("main"), StartedBy::Anyone, &hello),
            Greeting::Accept
        );
        assert_eq!(
            greet(build(7), Some("other"), StartedBy::Anyone, &hello),
            Greeting::Leave
        );
        let unnamed: Peer = serde_json::from_str(r#"{"version":"0.9","session":1}"#).unwrap();
        let older = Hello {
            came_with: None,
            nessa: unnamed,
            ..hello
        };
        assert_eq!(
            greet(build(7), None, StartedBy::Anyone, &older),
            Greeting::OtherVersion
        );
    }

    #[test]
    fn a_proof_holds_only_for_its_token_role_and_nonce() {
        let made = proof("secret", Role::Panel, "n1");
        assert!(proven("secret", Role::Panel, "n1", &made));
        assert!(!proven("secreT", Role::Panel, "n1", &made));
        assert!(!proven("secret", Role::Nessa, "n1", &made));
        assert!(!proven("secret", Role::Panel, "n2", &made));
        assert!(!proven("secret", Role::Panel, "n1", &made[1..]));
        assert_eq!(made.len(), 64);
    }

    #[test]
    fn a_state_too_long_for_one_line_keeps_its_offer_without_the_notes() {
        let release = |notes: &str| -> crate::updater::Release {
            serde_json::from_value(serde_json::json!({
                "from": "1.0.0", "version": "1.1.0", "notes": notes
            }))
            .unwrap()
        };
        let long = NessaState {
            update: Some(release(&"\"".repeat(MAX_LINE as usize / 2))),
            ..NessaState::unconnected()
        }
        .fitted();
        let kept = long.update.expect("the offer stays");
        assert_eq!(kept.version, "1.1.0");
        assert_eq!(kept.notes, None);
        let short = NessaState {
            update: Some(release("Fixes")),
            ..NessaState::unconnected()
        }
        .fitted();
        assert_eq!(short.update.unwrap().notes.as_deref(), Some("Fixes"));
    }

    #[test]
    fn only_a_panel_launched_by_nessa_takes_an_argument() {
        assert_eq!(read_arguments(Role::Nessa, &[]), Ok(Launch::Plain));
        assert_eq!(read_arguments(Role::Panel, &[]), Ok(Launch::Plain));
        assert_eq!(
            read_arguments(Role::Panel, &[LAUNCHED_BY_NESSA.into()]),
            Ok(Launch::ByNessa)
        );
        assert!(read_arguments(Role::Nessa, &[LAUNCHED_BY_NESSA.into()]).is_err());
        assert!(read_arguments(Role::Nessa, &["login_shell".into()]).is_err());
        assert!(read_arguments(
            Role::Panel,
            &[LAUNCHED_BY_NESSA.into(), LAUNCHED_BY_NESSA.into()]
        )
        .is_err());
    }

    #[test]
    fn both_apps_keep_their_files_under_nessas_identifier() {
        let nessa: serde_json::Value =
            serde_json::from_str(include_str!("../../tauri.conf.json")).unwrap();
        let panel: serde_json::Value =
            serde_json::from_str(include_str!("../../panel/tauri.conf.json")).unwrap();
        let nessa = nessa["identifier"].as_str().unwrap();
        let panel = panel["identifier"].as_str().unwrap();
        assert_eq!(panel, format!("{nessa}{PANEL_IDENTIFIER_SUFFIX}"));
        assert_eq!(shared_identifier(panel), nessa);
        assert_eq!(shared_identifier(nessa), nessa);
    }

    #[test]
    fn a_bundled_nessa_starts_only_its_own_helper_and_a_bare_build_its_sibling() {
        let mac = Path::new("/Applications/Nessa.app/Contents/MacOS/Nessa");
        assert_eq!(
            other_executables(mac, Role::Panel),
            vec![PathBuf::from(
                "/Applications/Nessa.app/Contents/Library/LoginItems/Nessa Panel.app/Contents/MacOS/Nessa Panel"
            )]
        );
        let dev = Path::new("/repo/target/debug/nessa-app");
        assert_eq!(
            other_executables(dev, Role::Panel),
            vec![PathBuf::from(format!(
                "/repo/target/debug/nessa-panel{}",
                std::env::consts::EXE_SUFFIX
            ))]
        );
    }

    #[test]
    fn process_wide_duties_belong_to_nessa_and_never_to_the_panel() {
        for duty in Duty::ALL {
            assert!(Role::Nessa.owns(duty), "{duty:?}");
            assert!(!Role::Panel.owns(duty), "{duty:?}");
        }
    }

    #[test]
    fn both_roles_find_the_folder_that_holds_nessa() {
        let helper = Path::new(
            "/Applications/Nessa.app/Contents/Library/LoginItems/Nessa Panel.app/Contents/MacOS/Nessa Panel",
        );
        assert_eq!(
            nessa_folder(helper, Role::Panel),
            Some(PathBuf::from("/Applications/Nessa.app/Contents/MacOS"))
        );
        assert_eq!(
            nessa_folder(Path::new("/usr/bin/nessa-panel"), Role::Panel),
            Some(PathBuf::from("/usr/bin"))
        );
        assert_eq!(
            nessa_folder(
                Path::new("/Applications/Nessa.app/Contents/MacOS/Nessa"),
                Role::Nessa
            ),
            Some(PathBuf::from("/Applications/Nessa.app/Contents/MacOS"))
        );
        assert_eq!(
            nessa_folder(
                Path::new("/tmp/Nessa Panel.app/Contents/MacOS/Nessa Panel"),
                Role::Panel
            ),
            None
        );
    }

    #[test]
    fn the_helper_reads_shared_resources_from_the_enclosing_app() {
        let helper = Path::new(
            "/Applications/Nessa.app/Contents/Library/LoginItems/Nessa Panel.app/Contents/MacOS/Nessa Panel",
        );
        let own = PathBuf::from(
            "/Applications/Nessa.app/Contents/Library/LoginItems/Nessa Panel.app/Contents/Resources",
        );
        assert_eq!(
            shared_resources(Some(helper), own),
            PathBuf::from("/Applications/Nessa.app/Contents/Resources")
        );

        let nessa = Path::new("/Applications/Nessa.app/Contents/MacOS/Nessa");
        let resources = PathBuf::from("/Applications/Nessa.app/Contents/Resources");
        assert_eq!(shared_resources(Some(nessa), resources.clone()), resources);

        let stray = Path::new("/tmp/Nessa Panel.app/Contents/MacOS/Nessa Panel");
        let beside = PathBuf::from("/tmp/Nessa Panel.app/Contents/Resources");
        assert_eq!(shared_resources(Some(stray), beside.clone()), beside);
        assert_eq!(shared_resources(None, beside.clone()), beside);
    }

    #[test]
    fn the_helper_reaches_only_the_nessa_that_holds_it() {
        let panel = Path::new(
            "/Applications/Nessa.app/Contents/Library/LoginItems/Nessa Panel.app/Contents/MacOS/Nessa Panel",
        );
        assert_eq!(
            other_executables(panel, Role::Nessa),
            vec![PathBuf::from(
                "/Applications/Nessa.app/Contents/MacOS/Nessa"
            )]
        );
        let stray = Path::new("/tmp/Other.app/Contents/MacOS/nessa-panel");
        assert!(other_executables(stray, Role::Nessa).is_empty());
        let dev = Path::new("/repo/target/debug/nessa-panel");
        let found = other_executables(dev, Role::Nessa);
        assert!(found.contains(&PathBuf::from(format!(
            "/repo/target/debug/nessa-app{}",
            std::env::consts::EXE_SUFFIX
        ))));
    }
}
