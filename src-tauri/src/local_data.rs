//! Stage-scoped on-disk roots for client data ([ADR 0005](../../docs/adr/done/0005-stage-scoped-local-data.md)).
//!
//! The stage is embedded by the build; a runtime override can only confirm it,
//! never silently move a bundle into another namespace.

use std::{
    error::Error,
    ffi::OsString,
    fmt::{Display, Formatter, Result as FormatResult},
    path::{Path, PathBuf},
};

use sha2::{Digest, Sha256};
use tauri::{AppHandle, Manager};

use crate::settings::Service;

const ENV_STAGE: &str = "NESSA_STAGE";
const ENV_INSTANCE: &str = "NESSA_INSTANCE";
const ENV_DATA_DIR: &str = "NESSA_DATA_DIR";
const BUNDLE_STAGE: &str = env!("NESSA_BUNDLE_STAGE");

/// A runtime override that disagrees with the stage recorded in this bundle.
#[derive(Debug, PartialEq, Eq)]
pub struct StageMismatch {
    bundle: String,
    runtime: String,
}

impl Display for StageMismatch {
    fn fmt(&self, out: &mut Formatter<'_>) -> FormatResult {
        write!(
            out,
            "desktop startup refused: bundle stage {:?}, runtime NESSA_STAGE {:?}",
            self.bundle, self.runtime
        )
    }
}

impl Error for StageMismatch {}

pub fn shared_config_dir(app: &AppHandle) -> Option<PathBuf> {
    let identifier = crate::app_link::shared_identifier(&app.config().identifier);
    Some(app.path().config_dir().ok()?.join(identifier))
}

/// Directory under which `settings.json`, `shortcuts.json`, and later stores live.
pub fn config_root(app: &AppHandle, stage: &str) -> Option<PathBuf> {
    let base = shared_config_dir(app)?;
    match namespace_segment(stage, None) {
        None => Some(base),
        Some(segment) => Some(base.join(segment)),
    }
}

/// The stage embedded in this bundle, unless an equal runtime override confirms it.
pub fn process_stage() -> Result<String, StageMismatch> {
    let runtime = std::env::var_os(ENV_STAGE).map(|value| {
        value
            .into_string()
            .unwrap_or_else(|value| value.to_string_lossy().into_owned())
    });
    resolve_stage(BUNDLE_STAGE, runtime.as_deref())
}

fn resolve_stage(bundle: &str, runtime: Option<&str>) -> Result<String, StageMismatch> {
    if let Some(runtime) = runtime {
        if runtime.is_empty() || runtime.trim() != runtime || runtime != bundle {
            return Err(StageMismatch {
                bundle: bundle.to_owned(),
                runtime: runtime.to_owned(),
            });
        }
    }
    Ok(bundle.to_owned())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GatewayHome {
    pub data_root: PathBuf,
    pub instance: Option<String>,
}

impl GatewayHome {
    fn new(home: &Path, data_root: Option<PathBuf>, instance: Option<String>) -> Self {
        Self {
            data_root: data_root.unwrap_or_else(|| home.join(".nessa")),
            instance,
        }
    }

    fn of_run(home: &Path, variable: impl Fn(&str) -> Option<OsString>) -> Self {
        Self::new(
            home,
            variable(ENV_DATA_DIR).map(PathBuf::from),
            variable(ENV_INSTANCE).map(|value| value.to_string_lossy().into_owned()),
        )
    }

    pub fn digest(&self) -> String {
        Sha256::new()
            .chain_update(
                self.data_root
                    .components()
                    .collect::<PathBuf>()
                    .as_os_str()
                    .as_encoded_bytes(),
            )
            .chain_update([0])
            .chain_update(self.instance.as_deref().unwrap_or_default())
            .finalize()
            .iter()
            .take(8)
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    pub fn launcher_scope(&self, home: &Path, registers_gateway: bool) -> Option<String> {
        (!registers_gateway && *self != Self::new(home, None, None)).then(|| self.digest())
    }
}

pub fn gateway_home(
    home: &Path,
    service: &Service,
    registers_gateway: bool,
    variable: impl Fn(&str) -> Option<OsString>,
) -> GatewayHome {
    let run = (!registers_gateway).then(|| GatewayHome::of_run(home, variable));
    let settings = GatewayHome::new(home, service.data_root.clone(), service.instance.clone());
    if let Some(run) = &run {
        if settings_overruled(home, &settings, run) {
            tracing::warn!(
                target: "nessa.launch",
                run_instance = ?run.instance,
                run_data_root = %run.data_root.display(),
                settings_instance = ?settings.instance,
                settings_data_root = %settings.data_root.display(),
                "the settings name another gateway than this development run; using the run's. Set NESSA_INSTANCE and NESSA_DATA_DIR to choose one"
            );
        }
    }
    run.unwrap_or(settings)
}

fn settings_overruled(home: &Path, settings: &GatewayHome, run: &GatewayHome) -> bool {
    settings != run && *settings != GatewayHome::new(home, None, None)
}

/// `None` means use the bare config dir (`prod` only).
fn namespace_segment(stage: &str, instance: Option<&str>) -> Option<String> {
    if stage.trim().eq_ignore_ascii_case("prod") {
        return None;
    }
    let stage_seg = sanitize_segment(stage);
    match instance.map(sanitize_segment).filter(|s| !s.is_empty()) {
        Some(instance_seg) => Some(format!("{stage_seg}-{instance_seg}")),
        None => Some(stage_seg),
    }
}

/// Filesystem-safe single path segment: letters, digits, `.`, `_`, `-`.
/// Path separators split into joined parts; `.` / `..` parts are dropped.
/// Empty input becomes `unnamed`.
fn sanitize_segment(raw: &str) -> String {
    let mut parts: Vec<String> = Vec::new();
    for part in raw.split(['/', '\\']) {
        let mut cleaned = String::with_capacity(part.len());
        for ch in part.chars() {
            if ch.is_ascii_alphanumeric() || ch == '.' || ch == '_' || ch == '-' {
                cleaned.push(ch);
            } else {
                cleaned.push('-');
            }
        }
        let trimmed = cleaned.trim_matches('-');
        if trimmed.is_empty() || trimmed == "." || trimmed == ".." {
            continue;
        }
        parts.push(trimmed.to_string());
    }
    if parts.is_empty() {
        String::from("unnamed")
    } else {
        parts.join("-")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(data_root: Option<&str>, instance: Option<&str>) -> GatewayHome {
        GatewayHome::new(
            Path::new("/home"),
            data_root.map(PathBuf::from),
            instance.map(str::to_owned),
        )
    }

    fn chosen(
        settings: &GatewayHome,
        registers_gateway: bool,
        run: &[(&str, &str)],
    ) -> GatewayHome {
        let service = Service {
            data_root: Some(settings.data_root.clone()),
            instance: settings.instance.clone(),
            ..Service::default()
        };
        gateway_home(Path::new("/home"), &service, registers_gateway, |name| {
            run.iter()
                .find(|(variable, _)| *variable == name)
                .map(|(_, value)| OsString::from(value))
        })
    }

    #[test]
    fn spec_gwhome_001_a_development_run_decides_whatever_the_settings_say() {
        for settings in [
            at(None, None),
            at(None, Some("main")),
            at(None, Some("other")),
            at(Some("/elsewhere"), None),
        ] {
            assert_eq!(chosen(&settings, false, &[]), at(None, None));
            assert_eq!(
                chosen(&settings, false, &[("NESSA_INSTANCE", "main")]),
                at(None, Some("main"))
            );
            assert_eq!(
                chosen(&settings, false, &[("NESSA_INSTANCE", "")]),
                at(None, Some(""))
            );
            assert_eq!(
                chosen(&settings, false, &[("NESSA_DATA_DIR", "/data")]),
                at(Some("/data"), None)
            );
        }
    }

    #[test]
    fn spec_gwhome_002_an_app_that_registers_its_gateway_keeps_the_settings() {
        let run = [("NESSA_INSTANCE", "run"), ("NESSA_DATA_DIR", "/run")];
        for settings in [at(None, None), at(Some("/elsewhere"), Some("main"))] {
            assert_eq!(chosen(&settings, true, &run), settings);
            assert_eq!(settings.launcher_scope(Path::new("/home"), true), None);
        }
    }

    #[test]
    fn spec_gwhome_004_only_another_home_has_a_launcher_scope_of_its_own() {
        let scope = |home: GatewayHome| home.launcher_scope(Path::new("/home"), false);
        assert_eq!(scope(at(None, None)), None);
        let scopes = [
            scope(at(None, Some("main"))).unwrap(),
            scope(at(None, Some("other"))).unwrap(),
            scope(at(Some("/data"), None)).unwrap(),
            scope(at(Some("/data"), Some("main"))).unwrap(),
        ];
        for (index, scope) in scopes.iter().enumerate() {
            assert!(!scopes[index + 1..].contains(scope));
        }
        assert_eq!(
            scope(at(Some("/data/"), None)),
            scope(at(Some("/data"), None))
        );
    }

    #[test]
    fn spec_gwhome_001_only_settings_that_name_another_gateway_are_reported() {
        let home = Path::new("/home");
        let main = at(None, Some("main"));
        let plain = at(None, None);
        assert!(settings_overruled(home, &main, &plain));
        assert!(settings_overruled(home, &main, &at(None, Some("other"))));
        assert!(settings_overruled(home, &at(Some("/data"), None), &plain));
        assert!(!settings_overruled(home, &main, &main));
        assert!(!settings_overruled(home, &plain, &main));
    }

    #[test]
    fn prod_uses_bare_root_even_with_instance() {
        assert_eq!(namespace_segment("prod", None), None);
        assert_eq!(namespace_segment("prod", Some("feat")), None);
        assert_eq!(namespace_segment("PROD", None), None);
    }

    #[test]
    fn open_stage_names_get_their_own_segment() {
        assert_eq!(namespace_segment("dev", None).as_deref(), Some("dev"));
        assert_eq!(
            namespace_segment("dogfood", None).as_deref(),
            Some("dogfood")
        );
        assert_eq!(namespace_segment("alpha", None).as_deref(), Some("alpha"));
    }

    #[test]
    fn instance_joins_with_a_dash() {
        assert_eq!(
            namespace_segment("dev", Some("feat-tabs")).as_deref(),
            Some("dev-feat-tabs")
        );
    }

    #[test]
    fn sanitize_rejects_path_traversal_shapes() {
        assert_eq!(sanitize_segment(".."), "unnamed");
        assert_eq!(sanitize_segment("a/b"), "a-b");
        assert_eq!(sanitize_segment("feat/tabs"), "feat-tabs");
        assert_eq!(
            namespace_segment("../x", Some("y/z")).as_deref(),
            Some("x-y-z")
        );
    }

    #[test]
    fn prod_is_case_insensitive_for_bare_path() {
        assert_eq!(namespace_segment("Prod", None), None);
    }

    #[test]
    fn absent_or_equal_runtime_stage_uses_the_bundle_stage() {
        assert_eq!(resolve_stage("dev", None), Ok("dev".into()));
        assert_eq!(resolve_stage("prod", Some("prod")), Ok("prod".into()));
    }

    #[test]
    fn blank_or_different_runtime_stage_names_both_values() {
        for runtime in ["", " dev ", "prod"] {
            let error = resolve_stage("dev", Some(runtime)).unwrap_err();
            assert_eq!(error.bundle, "dev");
            assert_eq!(error.runtime, runtime);
            let message = error.to_string();
            assert!(message.contains("bundle stage \"dev\""));
            assert!(message.contains(&format!("runtime NESSA_STAGE {runtime:?}")));
        }
    }
}
