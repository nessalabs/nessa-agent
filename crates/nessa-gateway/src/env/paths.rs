//! Server-owned data paths. No Tauri dependency and no process environment reads.
use super::EnvironmentError;
use std::path::{Path, PathBuf};

/// The private credential directory for this stage and instance.
pub(super) fn auth_directory(
    data_dir: Option<&str>,
    home: Option<&str>,
    stage: &str,
    instance: Option<&str>,
) -> Result<Option<PathBuf>, EnvironmentError> {
    Ok(namespace(data_dir, home, stage, instance)?
        .map(|(root, relative)| root.join(relative).join("auth")))
}

/// Where this stage's gateway writes its log. The launchd definition redirects
/// the service's stdout and stderr to `gateway.log` in here, so it is also
/// where the server finds the file it is itself writing into.
pub(super) fn log_directory(
    data_dir: Option<&str>,
    home: Option<&str>,
    stage: &str,
    instance: Option<&str>,
) -> Result<Option<PathBuf>, EnvironmentError> {
    Ok(namespace(data_dir, home, stage, instance)?
        .map(|(root, relative)| root.join(relative).join("logs")))
}

pub(super) fn endpoint_storage(
    data_dir: Option<&str>,
    home: Option<&str>,
    stage: &str,
    instance: Option<&str>,
) -> Result<Option<(PathBuf, PathBuf)>, EnvironmentError> {
    Ok(namespace(data_dir, home, stage, instance)?
        .map(|(root, relative)| (root, relative.join("logs"))))
}

pub(super) fn namespace_directory(
    data_dir: Option<&str>,
    home: Option<&str>,
    stage: &str,
    instance: Option<&str>,
) -> Result<Option<PathBuf>, EnvironmentError> {
    Ok(namespace(data_dir, home, stage, instance)?.map(|(root, relative)| root.join(relative)))
}

pub fn gateway_lock(namespace: &Path) -> PathBuf {
    namespace.join("gateway.lock")
}

pub fn egress_ledger(namespace: &Path) -> PathBuf {
    namespace.join("egress").join("ledger.sqlite")
}

pub fn egress_model_keys(namespace: &Path) -> PathBuf {
    namespace.join("egress").join("model-keys.json")
}

pub fn egress_report_accounts(namespace: &Path) -> PathBuf {
    namespace.join("egress").join("report-accounts.json")
}

pub fn turn_signer(namespace: &Path) -> PathBuf {
    namespace.join("turn-signer")
}

pub fn listen_record(namespace: &Path) -> PathBuf {
    namespace.join("run").join("listen.json")
}

pub fn gateway_socket(socket_directory: &Path, namespace: &Path) -> PathBuf {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(namespace.as_os_str().as_encoded_bytes());
    socket_directory
        .join(hex::encode(&digest[..8]))
        .join("gateway.sock")
}

pub fn host_install_root(home: &Path) -> PathBuf {
    home.join(".nessa").join("host")
}

pub fn host_data_root(home: &Path) -> PathBuf {
    host_install_root(home).join("data")
}

/// Resolve the stage/instance namespace beneath an absolute data root.
/// Explicit roots support isolated CI runs; default local data lives in ~/.nessa.
/// Reject ambiguous segments rather than allowing two instances to share credentials.
fn namespace(
    data_dir: Option<&str>,
    home: Option<&str>,
    stage: &str,
    instance: Option<&str>,
) -> Result<Option<(PathBuf, PathBuf)>, EnvironmentError> {
    for segment in std::iter::once(stage).chain(instance) {
        if segment.is_empty()
            || segment == "."
            || segment == ".."
            || !segment
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        {
            return Err(EnvironmentError::Backend("stage and NESSA_INSTANCE must be nonempty alphanumeric, hyphen or underscore segments"));
        }
    }
    let base = match (data_dir, home) {
        (Some(value), _) if Path::new(value).is_absolute() => PathBuf::from(value),
        (Some(_), _) => {
            return Err(EnvironmentError::Backend(
                "NESSA_DATA_DIR must be an absolute path",
            ))
        }
        (None, Some(value)) if Path::new(value).is_absolute() => Path::new(value).join(".nessa"),
        (None, Some(_)) => return Err(EnvironmentError::Backend("HOME must be an absolute path")),
        (None, None) => return Ok(None),
    };
    let mut relative = PathBuf::new();
    if stage != "prod" {
        relative.push(stage);
    }
    if let Some(value) = instance {
        relative.push("instances");
        relative.push(value);
    }
    Ok(Some((base, relative)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stage_and_instance_are_isolated_including_production() {
        let base = std::env::temp_dir().join("nessa-path-test");
        let path = |stage, instance| {
            auth_directory(base.to_str(), None, stage, instance)
                .unwrap()
                .unwrap()
        };
        assert_eq!(path("prod", None), base.join("auth"));
        assert_ne!(path("prod", None), path("prod", Some("worktree")));
        assert_ne!(path("dev", Some("one")), path("dev", Some("two")));
        assert_ne!(path("dev", None), path("ci", None));
    }

    #[test]
    fn host_data_root_is_its_own_prod_namespace() {
        let home = std::env::temp_dir().join("nessa-host-home");
        let data = host_data_root(&home);
        let namespace = namespace_directory(data.to_str(), None, "prod", None)
            .unwrap()
            .unwrap();
        assert_eq!(namespace, data);
        assert!(data.starts_with(host_install_root(&home)));
        assert_eq!(gateway_lock(&namespace), data.join("gateway.lock"));
        assert_eq!(listen_record(&namespace), data.join("run/listen.json"));
    }

    #[test]
    fn socket_paths_differ_per_namespace_and_fit_the_socket_limit() {
        let sockets = Path::new("/run/user/1000/nessa");
        let one = gateway_socket(sockets, Path::new("/home/a/.nessa"));
        let two = gateway_socket(sockets, Path::new("/home/a/.nessa/dev"));
        assert_ne!(one, two);
        assert_eq!(one, gateway_socket(sockets, Path::new("/home/a/.nessa")));
        assert!(one.as_os_str().len() < 104);
    }

    #[test]
    fn rejects_traversal_and_relative_roots() {
        for instance in ["..", "", "one/two", "one two"] {
            assert!(auth_directory(Some("/data"), None, "dev", Some(instance)).is_err());
        }
        assert!(auth_directory(Some("relative"), None, "dev", None).is_err());
        assert_eq!(auth_directory(None, None, "dev", None).unwrap(), None);
    }

    /// Credentials and logs share one namespace and differ only in their leaf,
    /// so the log the server bounds is the one its own launchd service writes.
    #[test]
    fn logs_sit_beside_credentials_in_the_same_namespace() {
        let base = std::env::temp_dir().join("nessa-path-test");
        let logs = |stage, instance| {
            log_directory(base.to_str(), None, stage, instance)
                .unwrap()
                .unwrap()
        };
        assert_eq!(logs("prod", None), base.join("logs"));
        assert_eq!(
            logs("dev", Some("one")),
            base.join("dev/instances/one/logs")
        );
        assert_eq!(
            logs("dev", Some("one")).parent(),
            auth_directory(base.to_str(), None, "dev", Some("one"))
                .unwrap()
                .unwrap()
                .parent()
        );
        // The same rejected segments, because it is the same namespace.
        assert!(log_directory(Some("/data"), None, "dev", Some("..")).is_err());
        assert_eq!(log_directory(None, None, "dev", None).unwrap(), None);
    }
}
