use super::environment::read_optional;
use super::source::{EnvSource, SystemEnv};
use super::EnvironmentError;
use nessa_deployment::CellId;
use std::net::SocketAddr;
use std::path::PathBuf;

pub const CELL_ID: &str = "NESSA_CELL_ID";
pub const CELL_LISTEN: &str = "NESSA_CELL_LISTEN";
pub const CELL_DEPLOYMENTS: &str = "NESSA_CELL_DEPLOYMENTS";
pub const CELL_SOCKETS: &str = "NESSA_CELL_SOCKETS";
pub const CELL_DATABASE_URL: &str = "NESSA_CELL_DATABASE_URL";
pub const CELL_TENANCY_FILE: &str = "NESSA_CELL_TENANCY_FILE";
pub const CELL_GATEWAY: &str = "NESSA_CELL_GATEWAY";
pub const CELL_GATEWAY_ARGUMENTS: &str = "NESSA_CELL_GATEWAY_ARGUMENTS";
pub const CELL_SETTINGS: [&str; 8] = [
    CELL_ID,
    CELL_LISTEN,
    CELL_DEPLOYMENTS,
    CELL_SOCKETS,
    CELL_DATABASE_URL,
    CELL_TENANCY_FILE,
    CELL_GATEWAY,
    CELL_GATEWAY_ARGUMENTS,
];
const SERVER: &str = "server";
const NESSA_PREFIX: &str = "NESSA_";

#[derive(Clone, PartialEq, Eq)]
pub enum CellTenancy {
    Postgres(String),
    File(PathBuf),
}

impl std::fmt::Debug for CellTenancy {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Postgres(_) => formatter.write_str("Postgres"),
            Self::File(file) => formatter.debug_tuple("File").field(file).finish(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CellStore {
    pub cell: CellId,
    pub tenancy: CellTenancy,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CellSettings {
    pub store: CellStore,
    pub listen: SocketAddr,
    pub deployments: PathBuf,
    pub sockets: PathBuf,
    pub gateway: Option<PathBuf>,
    pub gateway_arguments: Vec<String>,
}

fn absolute(
    source: &impl EnvSource,
    key: &'static str,
    refusal: &'static str,
) -> Result<Option<PathBuf>, EnvironmentError> {
    match read_optional(source, key)?.map(PathBuf::from) {
        Some(path) if !path.is_absolute() => Err(EnvironmentError::Backend(refusal)),
        path => Ok(path),
    }
}

impl CellStore {
    pub fn from_system() -> Result<Self, EnvironmentError> {
        Self::load(&SystemEnv)
    }

    pub fn load(source: &impl EnvSource) -> Result<Self, EnvironmentError> {
        let cell = read_optional(source, CELL_ID)?
            .ok_or(EnvironmentError::Backend("NESSA_CELL_ID is not set"))?;
        let cell = CellId::new(cell)
            .map_err(|_| EnvironmentError::Backend("NESSA_CELL_ID is not a valid id"))?;
        let database = read_optional(source, CELL_DATABASE_URL)?;
        let file = absolute(
            source,
            CELL_TENANCY_FILE,
            "NESSA_CELL_TENANCY_FILE is not an absolute path",
        )?;
        let tenancy = match (database, file) {
            (Some(url), None) => CellTenancy::Postgres(url),
            (None, Some(file)) => CellTenancy::File(file),
            _ => {
                return Err(EnvironmentError::Backend(
                    "set one of NESSA_CELL_DATABASE_URL and NESSA_CELL_TENANCY_FILE",
                ))
            }
        };
        Ok(Self { cell, tenancy })
    }
}

impl CellSettings {
    pub fn from_system() -> Result<Self, EnvironmentError> {
        Self::load(&SystemEnv)
    }

    pub fn load(source: &impl EnvSource) -> Result<Self, EnvironmentError> {
        let store = CellStore::load(source)?;
        let listen = read_optional(source, CELL_LISTEN)?
            .ok_or(EnvironmentError::Backend("NESSA_CELL_LISTEN is not set"))?
            .parse()
            .map_err(|_| EnvironmentError::Backend("NESSA_CELL_LISTEN is not ADDRESS:PORT"))?;
        let deployments = absolute(
            source,
            CELL_DEPLOYMENTS,
            "NESSA_CELL_DEPLOYMENTS is not an absolute path",
        )?
        .ok_or(EnvironmentError::Backend(
            "NESSA_CELL_DEPLOYMENTS is not set",
        ))?;
        let sockets = absolute(
            source,
            CELL_SOCKETS,
            "NESSA_CELL_SOCKETS is not an absolute path",
        )?
        .ok_or(EnvironmentError::Backend("NESSA_CELL_SOCKETS is not set"))?;
        let gateway = absolute(
            source,
            CELL_GATEWAY,
            "NESSA_CELL_GATEWAY is not an absolute path",
        )?;
        let gateway_arguments = read_optional(source, CELL_GATEWAY_ARGUMENTS)?
            .unwrap_or_else(|| SERVER.to_owned())
            .split_whitespace()
            .map(str::to_owned)
            .collect();
        Ok(Self {
            store,
            listen,
            deployments,
            sockets,
            gateway,
            gateway_arguments,
        })
    }
}

pub fn inherited(variables: impl Iterator<Item = (String, String)>) -> Vec<(String, String)> {
    variables
        .filter(|(name, _)| !name.starts_with(NESSA_PREFIX))
        .collect()
}

pub fn inherited_from_system() -> Vec<(String, String)> {
    inherited(
        std::env::vars_os().filter_map(|(name, value)| {
            Some((name.into_string().ok()?, value.into_string().ok()?))
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::env::MockEnv;

    /// A path that is absolute on the host running the test, so the same
    /// settings load on Windows as well as Unix.
    fn host_path(path: &str) -> String {
        std::env::temp_dir()
            .join(path)
            .to_string_lossy()
            .into_owned()
    }

    fn full() -> MockEnv {
        MockEnv::new()
            .set(CELL_ID, "c1")
            .set(CELL_LISTEN, "0.0.0.0:7420")
            .set(CELL_DEPLOYMENTS, host_path("deployments"))
            .set(CELL_SOCKETS, host_path("cell"))
            .set(CELL_DATABASE_URL, "postgres://cell@db/cell")
    }

    #[test]
    fn spec_cellsettings_001_a_cell_names_its_id_listener_files_and_one_tenancy_store() {
        let settings = CellSettings::load(&full()).unwrap();
        assert_eq!(settings.store.cell.as_str(), "c1");
        assert_eq!(settings.listen.port(), 7420);
        assert_eq!(settings.gateway, None);
        assert_eq!(settings.gateway_arguments, vec!["server".to_owned()]);
        let provisioning = full().set(CELL_GATEWAY_ARGUMENTS, "server  --provision-local");
        assert_eq!(
            CellSettings::load(&provisioning).unwrap().gateway_arguments,
            vec!["server".to_owned(), "--provision-local".to_owned()]
        );
        assert_eq!(
            settings.store.tenancy,
            CellTenancy::Postgres("postgres://cell@db/cell".into())
        );
        assert!(!format!("{settings:?}").contains("postgres://"));
        let tenancy = host_path("tenancy.sqlite");
        let file = MockEnv::new()
            .set(CELL_ID, "c1")
            .set(CELL_TENANCY_FILE, &tenancy);
        assert_eq!(
            CellStore::load(&file).unwrap().tenancy,
            CellTenancy::File(tenancy.into())
        );
    }

    #[test]
    fn spec_cellsettings_001_a_cell_with_a_setting_missing_or_wrong_does_not_start() {
        for refused in [
            MockEnv::new(),
            full().set(CELL_ID, "Not A Label"),
            full().set(CELL_LISTEN, "7420"),
            full().set(CELL_DEPLOYMENTS, "relative"),
            full().set(CELL_SOCKETS, "relative"),
            full().set(CELL_TENANCY_FILE, "/data/tenancy.sqlite"),
            full().set(CELL_GATEWAY, "nessa"),
            MockEnv::new()
                .set(CELL_ID, "c1")
                .set(CELL_LISTEN, "0.0.0.0:7420")
                .set(CELL_DEPLOYMENTS, "/etc/nessa/deployments"),
            MockEnv::new()
                .set(CELL_ID, "c1")
                .set(CELL_TENANCY_FILE, "tenancy.sqlite"),
        ] {
            assert!(CellSettings::load(&refused).is_err(), "{refused:?}");
        }
    }

    #[test]
    fn spec_cellsettings_002_a_gateway_inherits_nothing_of_nessas_from_the_cell() {
        let kept = inherited(
            [
                ("PATH", "/bin"),
                ("NESSA_CELL_DATABASE_URL", "postgres://secret"),
                ("NESSA_STAGE", "prod"),
                ("AWS_REGION", "us-east-1"),
            ]
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value.to_owned())),
        );
        assert_eq!(
            kept,
            vec![
                ("PATH".to_owned(), "/bin".to_owned()),
                ("AWS_REGION".to_owned(), "us-east-1".to_owned()),
            ]
        );
    }
}
