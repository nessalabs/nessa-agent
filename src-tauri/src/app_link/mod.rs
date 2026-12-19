pub mod infrastructure;
mod replica;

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

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NessaState {
    pub above_setup: bool,
    pub update: Option<Release>,
    pub gateway: GatewayStartup,
    pub setups_recorded: u64,
}

impl NessaState {
    pub fn unconnected() -> Self {
        Self {
            above_setup: false,
            update: None,
            gateway: GatewayStartup::Unmanaged { revision: 0 },
            setups_recorded: 0,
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
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ToNessa {
    OpenWindow,
    RestartSetup,
    Summoned { showing: bool },
    InstallUpdate,
    RetryGateway,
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
    pub token: String,
    pub panel: Build,
    pub nessa: Peer,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Peer {
    pub version: String,
    pub session: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Welcome {
    Accepted,
    Leaving,
    OtherVersion,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkFile {
    pub port: u16,
    pub token: String,
}

pub const LINK_FILE: &str = "panel-link.json";

pub fn greet(token: &str, own: Build, version: &str, hello: &Hello) -> Option<Welcome> {
    if !same_token(token, &hello.token) {
        return None;
    }
    Some(if hello.nessa.version == version {
        Welcome::Accepted
    } else if hello.panel != own {
        Welcome::Leaving
    } else {
        Welcome::OtherVersion
    })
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
        (Role::Nessa, Some(contents)) => contents
            .parent()
            .filter(|bundle| bundle.file_name().is_some_and(|name| name == PANEL_BUNDLE))
            .and_then(Path::parent)
            .filter(|items| items.ends_with("Library/LoginItems"))
            .and_then(Path::parent)
            .and_then(Path::parent)
            .map(|outer| vec![outer.join("MacOS").join(NESSA_BUNDLE_EXECUTABLE)])
            .unwrap_or_default(),
        (Role::Nessa, None) => vec![
            directory.join(format!("{NESSA_BUNDLE_EXECUTABLE}{suffix}")),
            directory.join(format!("{NESSA_BINARY}{suffix}")),
        ],
    }
}

fn mac_contents(directory: &Path) -> Option<&Path> {
    (directory.file_name()? == "MacOS")
        .then(|| directory.parent())
        .flatten()
        .filter(|contents| contents.file_name().is_some_and(|name| name == "Contents"))
}

pub trait AppLauncher: Send + Sync {
    fn executable(&self, to: Role) -> Option<PathBuf>;
    fn launch(&self, to: Role) -> std::io::Result<()>;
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
            ToNessa::InstallUpdate,
            ToNessa::RetryGateway,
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
    fn the_panel_links_its_own_version_leaves_for_a_newer_build_on_disk_and_refuses_an_older_nessa()
    {
        let hello = |token: &str, length, version: &str| Hello {
            token: token.into(),
            panel: build(length),
            nessa: Peer {
                version: version.into(),
                session: 1,
            },
        };
        assert_eq!(
            greet("secret", build(7), "1.0", &hello("secret", 7, "1.0")),
            Some(Welcome::Accepted)
        );
        assert_eq!(
            greet("secret", build(7), "1.0", &hello("secret", 8, "1.0")),
            Some(Welcome::Accepted),
            "an old Nessa keeps its old panel after the app is replaced"
        );
        assert_eq!(
            greet("secret", build(7), "1.0", &hello("secret", 8, "1.1")),
            Some(Welcome::Leaving)
        );
        assert_eq!(
            greet("secret", build(7), "1.1", &hello("secret", 7, "1.0")),
            Some(Welcome::OtherVersion)
        );
        assert_eq!(
            greet("secret", build(7), "1.0", &hello("secreT", 7, "1.0")),
            None
        );
        assert_eq!(
            greet("secret", build(7), "1.0", &hello("secre", 7, "1.0")),
            None
        );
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
