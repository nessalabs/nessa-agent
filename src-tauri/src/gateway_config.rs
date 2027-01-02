use std::path::Path;

use tauri::{State, WebviewWindow};

use crate::composition::GatewayDeps;
use crate::platform::Host;
use crate::window_policy::{require_window_label, DESKTOP_ONLY};

#[tauri::command(async)]
pub fn open_gateway_config(
    window: WebviewWindow,
    deps: State<'_, GatewayDeps>,
) -> Result<(), String> {
    require_window_label(&window, DESKTOP_ONLY)?;
    open_config(deps.gateway_config.as_deref(), crate::platform::current())
}

fn open_config(path: Option<&Path>, host: &dyn Host) -> Result<(), String> {
    let path =
        path.ok_or_else(|| "The gateway's data folder isn't known to this app.".to_string())?;
    match std::fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_file() => {}
        Ok(_) => return Err("config.json isn't a regular file, so it wasn't opened.".into()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err("The gateway hasn't written its configuration file yet.".into())
        }
        Err(error) => return Err(format!("config.json couldn't be read: {error}.")),
    }
    host.open_file(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[derive(Default)]
    struct Recording(Mutex<Vec<std::path::PathBuf>>);

    impl Host for Recording {
        fn panel_size(&self, _: &tauri::WebviewWindow) -> Result<crate::host::PanelSize, String> {
            unreachable!("not a window host")
        }
        fn fit_viewport(&self, _: &tauri::WebviewWindow) -> Result<(), String> {
            unreachable!("not a window host")
        }
        fn watch_viewport(&self, _: &tauri::WebviewWindow) -> Result<(), String> {
            unreachable!("not a window host")
        }
        fn open_file(&self, path: &Path) -> Result<(), String> {
            self.0.lock().unwrap().push(path.to_path_buf());
            Ok(())
        }
    }

    fn opened(host: &Recording) -> Vec<std::path::PathBuf> {
        host.0.lock().unwrap().clone()
    }

    #[test]
    fn a_written_config_is_opened() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("config.json");
        std::fs::write(&file, "{}").unwrap();
        let host = Recording::default();
        assert_eq!(open_config(Some(&file), &host), Ok(()));
        assert_eq!(opened(&host), vec![file]);
    }

    #[test]
    fn no_namespace_or_no_file_opens_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let host = Recording::default();
        let unwritten = Err("The gateway hasn't written its configuration file yet.".into());
        let irregular = Err("config.json isn't a regular file, so it wasn't opened.".into());
        assert!(open_config(None, &host).is_err());
        assert_eq!(
            open_config(Some(&dir.path().join("config.json")), &host),
            unwritten
        );
        std::fs::create_dir(dir.path().join("config.json")).unwrap();
        assert_eq!(
            open_config(Some(&dir.path().join("config.json")), &host),
            irregular
        );
        assert!(opened(&host).is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn a_link_in_its_place_is_not_followed() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("elsewhere.json");
        std::fs::write(&target, "{}").unwrap();
        let link = dir.path().join("config.json");
        std::os::unix::fs::symlink(&target, &link).unwrap();
        let host = Recording::default();
        assert_eq!(
            open_config(Some(&link), &host),
            Err("config.json isn't a regular file, so it wasn't opened.".into())
        );
        assert!(opened(&host).is_empty());
    }
}
