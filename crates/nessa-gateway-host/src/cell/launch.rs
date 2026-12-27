use super::child::{Launch, Launches};
use super::front::Hosts;
use crate::env::{CELL_SETTINGS, DEPLOYMENT_ID, HOST, PORT, PUBLIC_ORIGIN, SOCKET_DIR};
use nessa_browser_sessions::served_origin::PublicOrigin;
use nessa_deployment::application::OrgTenancy;
use nessa_deployment::DeploymentId;
use std::collections::HashMap;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::RwLock;

pub const SETTINGS_SUFFIX: &str = ".env";
const LOOPBACK: &str = "127.0.0.1";
const ANY_PORT: &str = "0";

pub fn parse(text: &str) -> Result<Vec<(String, String)>, String> {
    let mut settings: Vec<(String, String)> = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let named = line.split_once('=').filter(|(name, _)| {
            !name.is_empty()
                && !name.starts_with(|first: char| first.is_ascii_digit())
                && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        });
        let Some((name, value)) = named else {
            return Err(format!("line {} is not NAME=value", index + 1));
        };
        if settings.iter().any(|(seen, _)| seen == name) {
            return Err(format!("{name} is set twice"));
        }
        settings.push((name.to_owned(), value.to_owned()));
    }
    Ok(settings)
}

pub fn authority(origin: &str) -> Option<String> {
    PublicOrigin::parse(origin)
        .ok()
        .map(|origin| origin.authority().to_owned())
}

fn setting<'a>(settings: &'a [(String, String)], name: &str) -> Option<&'a str> {
    settings
        .iter()
        .find(|(seen, _)| seen == name)
        .map(|(_, value)| value.as_str())
}

pub fn checked(
    deployment: &DeploymentId,
    settings: Vec<(String, String)>,
) -> Result<Vec<(String, String)>, String> {
    if let Some(named) = setting(&settings, DEPLOYMENT_ID) {
        if named != deployment.as_str() {
            return Err(format!("{DEPLOYMENT_ID} names {named}"));
        }
    }
    for (name, _) in &settings {
        if name == HOST
            || name == PORT
            || name == SOCKET_DIR
            || CELL_SETTINGS.contains(&name.as_str())
        {
            return Err(format!("{name} is the cell's to set"));
        }
    }
    Ok(settings)
}

pub struct SettingsFiles {
    directory: PathBuf,
    sockets: PathBuf,
    launched: AtomicU64,
    program: PathBuf,
    arguments: Vec<String>,
    inherited: Vec<(String, String)>,
    hosts: RwLock<HashMap<String, DeploymentId>>,
}

impl SettingsFiles {
    pub fn new(
        directory: PathBuf,
        sockets: PathBuf,
        program: PathBuf,
        arguments: Vec<String>,
        inherited: Vec<(String, String)>,
    ) -> Self {
        Self {
            directory,
            sockets,
            launched: AtomicU64::new(0),
            program,
            arguments,
            inherited,
            hosts: RwLock::new(HashMap::new()),
        }
    }

    fn fresh(&self) -> Result<PathBuf, String> {
        loop {
            let number = self.launched.fetch_add(1, Ordering::SeqCst);
            let directory = self.sockets.join(number.to_string());
            match std::fs::DirBuilder::new().mode(0o700).create(&directory) {
                Ok(()) => return Ok(directory),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(format!("{}: {error}", directory.display())),
            }
        }
    }

    fn file(&self, deployment: &DeploymentId) -> PathBuf {
        self.directory
            .join(format!("{}{SETTINGS_SUFFIX}", deployment.as_str()))
    }

    fn read(&self, deployment: &DeploymentId) -> Result<Vec<(String, String)>, String> {
        let file = self.file(deployment);
        let named = |error: String| format!("{}: {error}", file.display());
        let text = std::fs::read_to_string(&file).map_err(|error| named(error.to_string()))?;
        checked(deployment, parse(&text).map_err(named)?).map_err(named)
    }

    pub fn refresh(&self) -> std::io::Result<()> {
        let mut hosts: HashMap<String, Option<DeploymentId>> = HashMap::new();
        for entry in std::fs::read_dir(&self.directory)? {
            let name = entry?.file_name();
            let deployment = Path::new(&name)
                .to_str()
                .and_then(|name| name.strip_suffix(SETTINGS_SUFFIX))
                .and_then(|label| DeploymentId::new(label).ok());
            let Some(deployment) = deployment else {
                continue;
            };
            let Ok(settings) = self.read(&deployment) else {
                continue;
            };
            if let Some(host) = setting(&settings, PUBLIC_ORIGIN).and_then(authority) {
                hosts
                    .entry(host)
                    .and_modify(|taken| *taken = None)
                    .or_insert(Some(deployment));
            }
        }
        let hosts = hosts
            .into_iter()
            .filter_map(|(host, deployment)| Some((host, deployment?)))
            .collect();
        *self
            .hosts
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = hosts;
        Ok(())
    }
}

impl Launches for SettingsFiles {
    fn launch(&self, tenancy: &OrgTenancy) -> Result<Launch, String> {
        let settings = self.read(&tenancy.deployment)?;
        let sockets = self.fresh()?;
        let mut environment: Vec<(String, String)> = self
            .inherited
            .iter()
            .filter(|(name, _)| setting(&settings, name).is_none())
            .cloned()
            .collect();
        environment.extend(settings);
        environment.push((HOST.into(), LOOPBACK.into()));
        environment.push((PORT.into(), ANY_PORT.into()));
        environment.push((SOCKET_DIR.into(), sockets.display().to_string()));
        Ok(Launch {
            program: self.program.clone(),
            arguments: self.arguments.clone(),
            environment,
            sockets,
        })
    }
}

impl Hosts for SettingsFiles {
    fn deployment(&self, host: &str) -> Option<DeploymentId> {
        self.hosts
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(host)
            .cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_deployment::application::{Revision, TenancyState};
    use nessa_deployment::Epoch;

    fn id(name: &str) -> DeploymentId {
        DeploymentId::new(name).unwrap()
    }

    fn row(name: &str) -> OrgTenancy {
        OrgTenancy {
            deployment: id(name),
            organization: "o1".into(),
            state: TenancyState::Serving,
            placement_epoch: Epoch::new(1).unwrap(),
            revision: Revision::new(1),
        }
    }

    fn files(directory: &Path) -> SettingsFiles {
        let sockets = directory.join("sockets");
        let _ = std::fs::create_dir(&sockets);
        SettingsFiles::new(
            directory.to_path_buf(),
            sockets,
            "/opt/nessa".into(),
            vec!["server".into()],
            vec![
                ("PATH".into(), "/bin".into()),
                ("NESSA_STAGE".into(), "ci".into()),
            ],
        )
    }

    #[test]
    fn spec_celllaunch_001_a_settings_file_is_names_and_values() {
        assert_eq!(
            parse("# acme\n\nA=1\n B_2=x=y \nEMPTY=\n"),
            Ok(vec![
                ("A".into(), "1".into()),
                ("B_2".into(), "x=y".into()),
                ("EMPTY".into(), String::new()),
            ])
        );
        for text in ["A", "=1", "1A=2", "A B=1", "A=1\nA=2", "export A=1"] {
            assert!(parse(text).is_err(), "{text:?}");
        }
    }

    #[test]
    fn spec_celllaunch_001_a_file_may_not_name_another_deployment_or_the_cells_settings() {
        let acme = id("acme");
        let own = vec![("NESSA_DEPLOYMENT_ID".to_owned(), "acme".to_owned())];
        assert_eq!(checked(&acme, own.clone()), Ok(own));
        for (name, value) in [
            ("NESSA_DEPLOYMENT_ID", "bolt"),
            ("NESSA_HOST", "0.0.0.0"),
            ("NESSA_PORT", "7420"),
            ("NESSA_SOCKET_DIR", "/run/other"),
            ("NESSA_CELL_ID", "c1"),
            ("NESSA_CELL_DATABASE_URL", "postgres://cell"),
            ("NESSA_CELL_GATEWAY", "/bin/other"),
        ] {
            let settings = vec![(name.to_owned(), value.to_owned())];
            assert!(checked(&acme, settings).is_err(), "{name}");
        }
        let gateways = vec![("NESSA_CELL_KMS_KEY_ID".to_owned(), "key".to_owned())];
        assert_eq!(checked(&acme, gateways.clone()), Ok(gateways));
    }

    #[test]
    fn spec_celllaunch_002_a_launch_is_the_cells_environment_then_the_file_then_the_address() {
        let directory = tempfile::tempdir().unwrap();
        std::fs::write(
            directory.path().join("acme.env"),
            "NESSA_STAGE=prod\nNESSA_DEPLOYMENT_ID=acme\n",
        )
        .unwrap();
        let files = files(directory.path());
        let launch = files.launch(&row("acme")).unwrap();
        assert_eq!(launch.program, PathBuf::from("/opt/nessa"));
        assert_eq!(launch.sockets, directory.path().join("sockets/0"));
        assert_eq!(
            launch.environment,
            vec![
                ("PATH".to_owned(), "/bin".to_owned()),
                ("NESSA_STAGE".to_owned(), "prod".to_owned()),
                ("NESSA_DEPLOYMENT_ID".to_owned(), "acme".to_owned()),
                ("NESSA_HOST".to_owned(), "127.0.0.1".to_owned()),
                ("NESSA_PORT".to_owned(), "0".to_owned()),
                (
                    "NESSA_SOCKET_DIR".to_owned(),
                    launch.sockets.display().to_string()
                ),
            ]
        );
        assert!(files.launch(&row("bolt")).is_err());
        std::fs::write(directory.path().join("bolt.env"), "NESSA_PORT=1\n").unwrap();
        assert!(files.launch(&row("bolt")).is_err());
    }

    #[test]
    fn spec_celllaunch_004_every_launch_gets_a_private_directory_no_launch_had_before() {
        use std::os::unix::fs::PermissionsExt;
        let directory = tempfile::tempdir().unwrap();
        std::fs::write(directory.path().join("acme.env"), "").unwrap();
        std::fs::write(directory.path().join("bolt.env"), "").unwrap();
        let sockets = directory.path().join("sockets");
        std::fs::create_dir_all(sockets.join("1")).unwrap();
        let files = files(directory.path());
        let first = files.launch(&row("acme")).unwrap().sockets;
        let second = files.launch(&row("bolt")).unwrap().sockets;
        let third = files.launch(&row("acme")).unwrap().sockets;
        assert_eq!(first, sockets.join("0"));
        assert_eq!(second, sockets.join("2"));
        assert_eq!(third, sockets.join("3"));
        for made in [&first, &second, &third] {
            let mode = std::fs::metadata(made).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o700, "{}", made.display());
        }
        let again = SettingsFiles::new(
            directory.path().to_path_buf(),
            sockets.clone(),
            "/opt/nessa".into(),
            Vec::new(),
            Vec::new(),
        );
        assert_eq!(
            again.launch(&row("acme")).unwrap().sockets,
            sockets.join("4")
        );
        std::fs::remove_dir_all(&sockets).unwrap();
        assert!(again.launch(&row("acme")).is_err());
    }

    #[test]
    fn spec_celllaunch_003_a_host_names_the_one_deployment_whose_file_claims_it() {
        let directory = tempfile::tempdir().unwrap();
        let write = |name: &str, origin: &str| {
            std::fs::write(
                directory.path().join(name),
                format!("NESSA_PUBLIC_ORIGIN={origin}\n"),
            )
            .unwrap();
        };
        write("acme.env", "https://acme.example.com");
        write("fern.env", "https://Fern.Example.com");
        write("gale.env", "http://acme.example.com");
        write("hale.env", "https://acme.example.com/");
        write("bolt.env", "https://bolt.example.com:8443");
        write("core.env", "https://shared.example.com");
        write("dune.env", "https://shared.example.com");
        write("edge.env", "https://edge.example.com/path");
        write("Not_A_Label.env", "https://label.example.com");
        write("notes.txt", "https://notes.example.com");
        let files = files(directory.path());
        assert_eq!(files.deployment("acme.example.com"), None);
        files.refresh().unwrap();
        assert_eq!(files.deployment("acme.example.com"), Some(id("acme")));
        assert_eq!(files.deployment("bolt.example.com:8443"), Some(id("bolt")));
        for host in [
            "bolt.example.com",
            "fern.example.com",
            "shared.example.com",
            "edge.example.com",
            "label.example.com",
            "notes.example.com",
        ] {
            assert_eq!(files.deployment(host), None, "{host}");
        }
        std::fs::remove_file(directory.path().join("dune.env")).unwrap();
        files.refresh().unwrap();
        assert_eq!(files.deployment("shared.example.com"), Some(id("core")));
    }
}
