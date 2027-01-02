use super::LeaseGrant;
use crate::{DeploymentId, LeaseTerm};
use async_trait::async_trait;
use std::fmt;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SchemaVersion {
    pub schema: String,
    pub component: &'static str,
    pub found: Option<i32>,
    pub expected: i32,
    pub upgradable: bool,
}

impl SchemaVersion {
    pub fn matches(&self) -> bool {
        self.found == Some(self.expected)
    }

    pub fn needs_upgrade(&self) -> bool {
        self.found.is_some() && !self.matches() && self.upgradable
    }

    pub fn conflicts(&self) -> bool {
        self.found
            .is_some_and(|found| found != self.expected && !self.upgradable)
    }

    pub fn differs(&self) -> bool {
        self.found.is_some_and(|found| found != self.expected)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RestoreSource {
    pub database_url: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AdminError {
    Held { until_lease_expiry: bool },
    Deposed,
    NotThisDeployment,
    Mismatch(Vec<SchemaVersion>),
    Source(String),
    Unavailable(String),
}

impl fmt::Display for AdminError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Held { .. } => {
                formatter.write_str("a replica still holds this deployment's lease")
            }
            Self::Deposed => formatter.write_str("this lease grant is no longer the live lease"),
            Self::NotThisDeployment => {
                formatter.write_str("the confirmation names another deployment")
            }
            Self::Mismatch(versions) => {
                formatter.write_str("the database schema is from another version:")?;
                let any_conflict = versions.iter().any(SchemaVersion::conflicts);
                for version in versions.iter().filter(|version| {
                    if any_conflict {
                        version.conflicts()
                    } else {
                        version.differs()
                    }
                }) {
                    let found = version
                        .found
                        .map_or_else(|| "missing".to_owned(), |found| found.to_string());
                    write!(
                        formatter,
                        " {}.{} found {found} expected {};",
                        version.schema, version.component, version.expected
                    )?;
                }
                Ok(())
            }
            Self::Source(detail) => write!(formatter, "the restore source is not usable: {detail}"),
            Self::Unavailable(detail) => {
                write!(formatter, "deployment store unavailable: {detail}")
            }
        }
    }
}

impl std::error::Error for AdminError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Recreated {
    pub before: Option<LeaseTerm>,
    pub after: LeaseTerm,
}

#[async_trait]
pub trait DeploymentAdministration: Send + Sync + 'static {
    async fn schema_report(&self) -> Result<Vec<SchemaVersion>, AdminError>;

    async fn recreate(&self, confirm: &DeploymentId) -> Result<Recreated, AdminError>;

    async fn restorable(
        &self,
        grant: &LeaseGrant,
        source: &RestoreSource,
    ) -> Result<(), AdminError>;

    async fn adopt_restore(
        &self,
        grant: &LeaseGrant,
        source: &RestoreSource,
    ) -> Result<LeaseTerm, AdminError>;
}
