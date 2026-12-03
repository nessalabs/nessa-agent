use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State, WebviewWindow};

#[cfg(unix)]
pub const FORWARD_CHANGED: &str = "ssh-forward-changed";

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HeldHost {
    pub gateway_id: String,
    pub ssh_alias: String,
    pub local_port: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ForwardWire {
    pub forward: u64,
    pub seq: u64,
    pub gateway_id: String,
    pub ssh_alias: String,
    pub port: u16,
    pub phase: &'static str,
    pub generation: u64,
    pub fails: u32,
    pub detail: Option<String>,
}

#[cfg(unix)]
#[derive(Debug, Clone)]
pub struct CliPlace {
    pub nessa: std::path::PathBuf,
    pub stage: String,
    pub data_dir: Option<std::path::PathBuf>,
    pub instance: Option<String>,
}

pub mod infrastructure;

pub use infrastructure::SshHosts;
#[cfg(unix)]
pub use infrastructure::SshPlace;

#[cfg(unix)]
fn wire(view: &nessa_ssh_forward::infrastructure::ForwardView) -> ForwardWire {
    ForwardWire {
        forward: view.forward,
        seq: view.seq,
        gateway_id: view.gateway_id.clone(),
        ssh_alias: view.alias.clone(),
        port: view.address.port(),
        phase: view.phase.word(),
        generation: view.generation,
        fails: view.fails,
        detail: view.detail.clone(),
    }
}

fn desktop(window: &WebviewWindow) -> Result<(), String> {
    if window.label() == crate::desktop_window::DESKTOP_WINDOW {
        Ok(())
    } else {
        Err("Only the desktop window manages SSH hosts.".into())
    }
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn ssh_forwards_hold(
    app: AppHandle,
    window: WebviewWindow,
    dependencies: State<'_, crate::composition::HostDependencies>,
    hosts: Vec<HeldHost>,
) -> Result<Vec<ForwardWire>, String> {
    desktop(&window)?;
    if hosts.len() > 64 {
        return Err("Too many SSH hosts.".into());
    }
    let state = dependencies.ssh_hosts.clone();
    #[cfg(unix)]
    {
        use tauri::Emitter;
        blocking(move || {
            state.hold(
                &hosts,
                std::sync::Arc::new(move |wire| {
                    let _ = app.emit(FORWARD_CHANGED, wire);
                }),
            )
        })
        .await
    }
    #[cfg(not(unix))]
    {
        let _ = (app, state, hosts);
        Err("SSH hosts need macOS or Linux.".into())
    }
}

#[tauri::command]
pub async fn ssh_forward_retry(
    window: WebviewWindow,
    dependencies: State<'_, crate::composition::HostDependencies>,
    gateway_id: String,
) -> Result<(), String> {
    desktop(&window)?;
    let state = dependencies.ssh_hosts.clone();
    #[cfg(unix)]
    {
        blocking(move || state.retry(&gateway_id)).await
    }
    #[cfg(not(unix))]
    {
        let _ = (state, gateway_id);
        Err("SSH hosts need macOS or Linux.".into())
    }
}

fn valid_alias(alias: &str) -> Result<(), String> {
    nessa_ssh_forward::domain::SshAlias::parse(alias)
        .map(|_| ())
        .map_err(|_| format!("{alias} is not an ssh name."))
}

fn host_args(action: &str, alias: Option<&str>) -> Result<Vec<String>, String> {
    match (action, alias) {
        ("list", None) => Ok(vec!["list".into()]),
        ("add" | "update" | "remove", Some(alias)) => {
            valid_alias(alias)?;
            Ok(vec![action.to_owned(), alias.to_owned()])
        }
        _ => Err("Unknown SSH host action.".into()),
    }
}

#[tauri::command]
pub async fn ssh_host_run(
    window: WebviewWindow,
    dependencies: State<'_, crate::composition::HostDependencies>,
    action: String,
    alias: Option<String>,
) -> Result<serde_json::Value, String> {
    desktop(&window)?;
    let args = host_args(&action, alias.as_deref())?;
    let hosts = dependencies.ssh_hosts.clone();
    let output = blocking(move || hosts.run(&args, alias.as_deref())).await?;
    let text = String::from_utf8_lossy(&output.stdout);
    text.trim()
        .lines()
        .rev()
        .find(|line| line.starts_with('{'))
        .and_then(|line| serde_json::from_str(line).ok())
        .ok_or_else(|| {
            let said = String::from_utf8_lossy(&output.stderr);
            format!(
                "nessa host {action} answered nothing: {}",
                said.trim().lines().last().unwrap_or("")
            )
        })
}

#[tauri::command]
pub async fn ssh_host_open(
    window: WebviewWindow,
    dependencies: State<'_, crate::composition::HostDependencies>,
    alias: String,
) -> Result<(), String> {
    desktop(&window)?;
    valid_alias(&alias)?;
    let hosts = dependencies.ssh_hosts.clone();
    blocking(move || hosts.open(&alias)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_window_s_asks_run_and_only_on_an_ssh_name() {
        assert_eq!(host_args("list", None).unwrap(), ["list"]);
        assert_eq!(host_args("add", Some("lab")).unwrap(), ["add", "lab"]);
        assert_eq!(host_args("update", Some("lab")).unwrap(), ["update", "lab"]);
        assert!(host_args("list", Some("lab")).is_err());
        assert!(host_args("add", None).is_err());
        assert!(host_args("open", Some("lab")).is_err());
        assert!(host_args("status", Some("lab")).is_err());
        assert!(host_args("remove", Some("-oProxyCommand=sh")).is_err());
        assert!(host_args("add", Some("lab; rm -rf /")).is_err());
    }

    #[test]
    fn a_host_from_the_window_names_only_its_gateway_alias_and_port() {
        let host: HeldHost = serde_json::from_value(serde_json::json!({
            "gatewayId": "gw-lab",
            "sshAlias": "lab",
            "localPort": 51234,
        }))
        .unwrap();
        assert_eq!(host.local_port, 51234);
        assert!(serde_json::from_value::<HeldHost>(serde_json::json!({
            "gatewayId": "gw-lab",
            "sshAlias": "lab",
            "localPort": 51234,
            "credential": "secret",
        }))
        .is_err());
    }
}
