pub const TOGGLE_SURFACE: &str = "nessa://toggle-surface";
#[cfg(target_os = "macos")]
pub const MENU_SHORTCUT: &str = "nessa://menu-shortcut";

#[cfg(any(target_os = "macos", test))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct MenuShortcut {
    pub code: &'static str,
    pub key: &'static str,
    pub shift: bool,
}
pub const FOCUS_COMPOSER: &str = "nessa://focus-composer";
pub const SUMMONED: &str = "nessa://summoned";
pub const PANEL_SIZED: &str = "nessa://panel-sized";
#[cfg_attr(not(any(target_os = "macos", target_os = "linux")), allow(dead_code))]
pub const RESIZE_STARTED: &str = "nessa://resize-started";
#[cfg_attr(not(any(target_os = "macos", target_os = "linux")), allow(dead_code))]
pub const RESIZE_ENDED: &str = "nessa://resize-ended";
pub const UPDATE_AVAILABLE: &str = "nessa://update-available";
pub const UPDATE_PROGRESS: &str = "nessa://update-progress";
pub const UPDATE_FAILED: &str = "nessa://update-failed";
pub const UPDATE_WITHDRAWN: &str = "nessa://update-withdrawn";

pub const LINK_NOT_OPENED: &str = "nessa://link-not-opened";
pub const PATHS_DRAGGING: &str = "nessa://paths-dragging";
pub const PATHS_DROP_BEGAN: &str = "nessa://paths-drop-began";
pub const PATHS_DROPPED: &str = "nessa://paths-dropped";
pub const CALL_PILL_PICTURE: &str = "nessa://call-pill-picture";
pub const CALL_PILL_PRESS: &str = "nessa://call-pill-press";
pub const PERMISSION_GRANT_VIEW: &str = "nessa://permission-grant-view";
pub const SETUP_RECORDED: &str = "nessa://setup-recorded";
pub const GATEWAY_STARTUP: &str = "nessa://gateway-startup";
#[cfg(any(target_os = "macos", test))]
pub const RUNTIME_COPY: &str = "nessa://runtime-copy";

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg(any(target_os = "macos", test))]
pub struct RuntimeCopy {
    pub state: RuntimeCopyState,
    pub files_completed: u64,
    pub files_total: u64,
    pub bytes_completed: u64,
    pub bytes_total: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg(any(target_os = "macos", test))]
pub enum RuntimeCopyState {
    Copying,
    Settled,
}
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub const REVIEW_NOTICE_OPENED: &str = "nessa://review-notice-opened";

pub const INSTALLED_APPS_CHANGED: &str = "nessa://installed-apps-changed";
pub const BROWSER_POPUP: &str = "nessa://browser-popup";
pub const BROWSER_DOWNLOADS: &str = "nessa://browser-downloads";
pub const BROWSER_HISTORY: &str = "nessa://browser-history";
pub const BROWSER_PERMISSION: &str = "nessa://browser-permission";
pub const BROWSER_OPEN_TAB: &str = "nessa://browser-open-tab";
pub const BROWSER_INPUT: &str = "nessa://browser-input";
pub const BROWSER_REPAINTED: &str = "nessa://browser-repainted";
pub const BROWSER_SWIPE: &str = "nessa://browser-swipe";
pub const BROWSER_PASSKEY: &str = "nessa://browser-passkey";
pub const BROWSER_BLOCKED: &str = "nessa://browser-blocked";

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
pub enum HostStartup {
    Ready,
    #[cfg(any(target_os = "macos", test))]
    InstallRequired,
    Refused {
        details: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
pub enum GatewayStartup {
    Unmanaged { revision: u64 },
    Starting { revision: u64, step: StartupStep },
    Ready { revision: u64 },
    Failed { revision: u64, message: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StartupStep {
    Preparing,
    Replacing,
    Launching,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum NotOpened {
    Refused,
    OpenerFailed,
}

impl NotOpened {
    pub fn as_sentence(self) -> &'static str {
        match self {
            Self::Refused => "refused to open",
            Self::OpenerFailed => "could not open",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct LinkNotOpened {
    pub url: String,
    pub reason: NotOpened,
    pub detail: Option<String>,
}

impl LinkNotOpened {
    pub fn refused(url: &str) -> Self {
        Self {
            url: url.into(),
            reason: NotOpened::Refused,
            detail: None,
        }
    }

    pub fn failed(url: &str, detail: &str) -> Self {
        Self {
            url: url.into(),
            reason: NotOpened::OpenerFailed,
            detail: Some(detail.into()),
        }
    }
}

#[derive(Clone, serde::Serialize)]
pub struct PanelSize {
    pub width: f64,
    pub height: f64,
}

impl PanelSize {
    pub fn from_logical(width: f64, height: f64) -> Option<Self> {
        if width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0 {
            Some(Self { width, height })
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {

    fn declared_events(source: &str) -> Vec<&str> {
        source
            .lines()
            .filter(|line| line.starts_with("pub const"))
            .filter_map(|line| {
                let start = line.find("\"nessa://")? + 1;
                let literal = &line[start..];
                Some(&literal[..literal.find('"')?])
            })
            .collect()
    }

    #[test]
    fn shell_listens_for_every_host_event() {
        let shell = include_str!("../../src/host/window.ts");
        let events = declared_events(include_str!("host.rs"));

        assert!(
            events.len() >= 9,
            "only {} event names were found in host.rs; the scrape is broken",
            events.len()
        );
        for event in events {
            assert!(
                shell.contains(&format!("\"{event}\"")),
                "src/host/window.ts does not list {event}"
            );
        }
    }

    #[test]
    fn shell_panel_size_matches_the_host() {
        let shell = include_str!("../../src/host/window.ts");
        let at = shell
            .find("export interface PanelSize")
            .expect("src/host/window.ts is missing PanelSize");
        let body = &shell[at..];
        let end = body.find('}').expect("PanelSize closes");
        let declared = &body[..end];

        for field in ["width", "height"] {
            assert!(
                declared.contains(&format!("{field}: number")),
                "src/host/window.ts PanelSize is missing {field}"
            );
        }
    }

    #[test]
    fn shell_gateway_startup_matches_the_host() {
        let shell = include_str!("../../src/startup/application/ports.ts");
        let at = shell
            .find("export type GatewayStartup")
            .expect("the shell is missing GatewayStartup");
        let declaration = &shell[at..];
        let end = declaration
            .find("export interface GatewayStartupSource")
            .expect("GatewayStartup declaration closes before its source");
        let declaration = &declaration[..end];

        assert!(declaration.contains("revision: number"));
        for state in ["unmanaged", "starting", "ready", "failed"] {
            assert!(
                declaration.contains(&format!("state: \"{state}\"")),
                "GatewayStartup is missing {state}"
            );
        }
        assert!(declaration.contains("message: string"));
        assert!(declaration.contains("step: StartupStep"));
        let at = shell
            .find("export type StartupStep")
            .expect("the shell is missing StartupStep");
        let steps = &shell[at..shell[at..].find('\n').map(|end| at + end).unwrap()];
        for step in ["preparing", "replacing", "launching"] {
            assert!(
                steps.contains(&format!("\"{step}\"")),
                "StartupStep is missing {step}"
            );
        }
    }

    #[test]
    fn shell_runtime_copy_matches_the_host() {
        let host = include_str!("host.rs");
        let shell = include_str!("../../src/host/window.ts");
        let struct_at = host
            .find("pub struct RuntimeCopy {")
            .expect("host.rs is missing RuntimeCopy");
        let attribute = serde_attribute_before(host, struct_at);
        assert!(
            attribute.starts_with("#[serde(rename_all = \"camelCase\")]"),
            "RuntimeCopy fields cross the seam in camelCase"
        );
        let body = item_body(host, struct_at);

        let shell_at = shell
            .find("export interface RuntimeCopy")
            .expect("src/host/window.ts is missing RuntimeCopy");
        let declared = &shell[shell_at..];
        let shell_close = declared.find('}').expect("RuntimeCopy closes");
        let declared = &declared[..shell_close];

        let mut counted = 0;
        for line in body.lines() {
            let Some(rest) = line.trim().strip_prefix("pub ") else {
                continue;
            };
            let Some((name, ty)) = rest.split_once(':') else {
                continue;
            };
            let name = name.trim();
            let ty = ty.trim().trim_end_matches(',');
            if ty == "RuntimeCopyState" {
                let union = runtime_copy_states(host);
                assert!(
                    declared.contains(&format!("{name}: {union}")),
                    "RuntimeCopy.{name} is not the host's {union}"
                );
                continue;
            }
            let camel = snake_to_camel(name);
            assert!(
                declared.contains(&format!("{camel}: number")),
                "src/host/window.ts RuntimeCopy is missing {camel}"
            );
            counted += 1;
        }
        assert!(
            counted >= 4,
            "only {counted} RuntimeCopy counters were found; the scrape is broken"
        );
    }

    #[cfg(test)]
    fn serde_attribute_before(source: &str, at: usize) -> &str {
        let prelude = &source[..at];
        let serde_at = prelude
            .rfind("#[serde(")
            .expect("the item is missing its serde attribute");
        &prelude[serde_at..]
    }

    #[cfg(test)]
    fn item_body(source: &str, at: usize) -> &str {
        let body = &source[at..];
        let close = body.find('}').expect("the item closes");
        &body[..close]
    }

    #[cfg(test)]
    fn runtime_copy_states(host: &str) -> String {
        let enum_at = host
            .find("pub enum RuntimeCopyState {")
            .expect("host.rs is missing RuntimeCopyState");
        let attribute = serde_attribute_before(host, enum_at);
        assert!(
            attribute.starts_with("#[serde(rename_all = \"kebab-case\")]"),
            "RuntimeCopyState crosses the seam in kebab-case"
        );
        let mut states = Vec::new();
        for line in item_body(host, enum_at).lines().skip(1) {
            let line = line.trim().trim_end_matches(',');
            if line.is_empty() || line.starts_with("//") || line.starts_with('#') {
                continue;
            }
            assert!(
                line.chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || ch == '_'),
                "RuntimeCopyState variant {line} is not a plain name"
            );
            states.push(format!("\"{}\"", variant_to_kebab(line)));
        }
        assert!(
            !states.is_empty(),
            "no RuntimeCopyState variants were found; the scrape is broken"
        );
        states.join(" | ")
    }

    #[cfg(test)]
    fn snake_to_camel(name: &str) -> String {
        let mut out = String::new();
        let mut upper = false;
        for ch in name.chars() {
            if ch == '_' {
                upper = true;
            } else if upper {
                out.extend(ch.to_uppercase());
                upper = false;
            } else {
                out.push(ch);
            }
        }
        out
    }

    #[cfg(test)]
    fn variant_to_kebab(variant: &str) -> String {
        let mut out = String::new();
        for (index, ch) in variant.chars().enumerate() {
            if ch.is_uppercase() && index > 0 {
                out.push('-');
            }
            out.extend(ch.to_lowercase());
        }
        out
    }

    #[test]
    fn shell_host_startup_matches_the_host() {
        let shell = include_str!("../../src/startup/application/ports.ts");
        let at = shell
            .find("export type HostStartup")
            .expect("the shell is missing HostStartup");
        let declaration = &shell[at..];
        for piece in [
            "state: \"ready\"",
            "state: \"install-required\"",
            "state: \"refused\"",
            "details: string",
        ] {
            assert!(
                declaration.contains(piece),
                "HostStartup is missing {piece}"
            );
        }
    }
}
