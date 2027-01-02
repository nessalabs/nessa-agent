use super::MemoryLease;
use crate::application::{
    AdminError, DeploymentAdministration, LeaseGrant, Recreated, RestoreSource, SchemaVersion,
};
use crate::{DeploymentId, Epoch, Fenced, LeaseTerm};
use async_trait::async_trait;
use std::{
    collections::{BTreeMap, HashMap},
    sync::{Arc, Mutex, MutexGuard},
};

const COMPONENT: &str = "memory_store";
const VERSION: i32 = 1;

#[derive(Clone, Default)]
struct Store {
    fence: u64,
    rows: Vec<String>,
}

#[derive(Clone)]
struct Snapshot {
    version: i32,
    stores: BTreeMap<String, Store>,
}

struct State {
    stores: BTreeMap<String, Store>,
    sources: HashMap<String, Snapshot>,
    report: Option<Vec<SchemaVersion>>,
}

pub struct MemoryDeployment {
    id: DeploymentId,
    lease: Arc<MemoryLease>,
    state: Mutex<State>,
}

impl MemoryDeployment {
    pub fn new(id: DeploymentId, lease: Arc<MemoryLease>, stores: &[&str]) -> Self {
        Self {
            id,
            lease,
            state: Mutex::new(State {
                stores: stores
                    .iter()
                    .map(|name| ((*name).to_owned(), Store::default()))
                    .collect(),
                sources: HashMap::new(),
                report: None,
            }),
        }
    }

    pub fn set_schema_report(&self, versions: Vec<SchemaVersion>) {
        self.state().report = Some(versions);
    }

    pub fn lease(&self) -> &Arc<MemoryLease> {
        &self.lease
    }

    pub fn stores(&self) -> Vec<String> {
        self.state().stores.keys().cloned().collect()
    }

    pub fn write(&self, store: &str, epoch: Epoch, row: &str) -> Fenced {
        let mut state = self.state();
        let Some(store) = state.stores.get_mut(store) else {
            return Fenced::Deposed;
        };
        let answer = epoch.against(store.fence);
        if answer == Fenced::Holds {
            store.fence = epoch.get();
            store.rows.push(row.to_owned());
        }
        answer
    }

    pub fn rows(&self, store: &str) -> Vec<String> {
        self.state()
            .stores
            .get(store)
            .map(|store| store.rows.clone())
            .unwrap_or_default()
    }

    pub fn snapshot(&self) -> RestoreSource {
        self.keep(VERSION)
    }

    pub fn snapshot_of_another_version(&self) -> RestoreSource {
        self.keep(VERSION + 1)
    }

    fn keep(&self, version: i32) -> RestoreSource {
        let mut state = self.state();
        let stores = state
            .stores
            .iter()
            .map(|(name, store)| (name.clone(), store.clone()))
            .collect();
        let database_url = format!("memory:{}", state.sources.len());
        state
            .sources
            .insert(database_url.clone(), Snapshot { version, stores });
        RestoreSource { database_url }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

fn unavailable(error: std::io::Error) -> AdminError {
    AdminError::Unavailable(error.to_string())
}

#[async_trait]
impl DeploymentAdministration for MemoryDeployment {
    async fn schema_report(&self) -> Result<Vec<SchemaVersion>, AdminError> {
        let state = self.state();
        if let Some(report) = &state.report {
            return Ok(report.clone());
        }
        Ok(state
            .stores
            .keys()
            .map(|name| SchemaVersion {
                schema: name.clone(),
                component: COMPONENT,
                found: Some(VERSION),
                expected: VERSION,
                upgradable: false,
            })
            .collect())
    }

    async fn recreate(&self, confirm: &DeploymentId) -> Result<Recreated, AdminError> {
        if *confirm != self.id {
            return Err(AdminError::NotThisDeployment);
        }
        let mut state = self.state();
        let floor = state.stores.values().map(|store| store.fence).max();
        let Some((before, epoch)) = self
            .lease
            .recreate_if_free(floor.unwrap_or(0))
            .map_err(unavailable)?
        else {
            return Err(AdminError::Held {
                until_lease_expiry: true,
            });
        };
        for store in state.stores.values_mut() {
            *store = Store {
                fence: epoch,
                rows: Vec::new(),
            };
        }
        let after = self
            .lease
            .term()
            .ok_or_else(|| AdminError::Unavailable("the recreated lease has no term".into()))?;
        Ok(Recreated { before, after })
    }

    async fn restorable(
        &self,
        grant: &LeaseGrant,
        source: &RestoreSource,
    ) -> Result<(), AdminError> {
        self.with_source(grant, source, false).map(|_| ())
    }

    async fn adopt_restore(
        &self,
        grant: &LeaseGrant,
        source: &RestoreSource,
    ) -> Result<LeaseTerm, AdminError> {
        self.with_source(grant, source, true)
    }
}

impl MemoryDeployment {
    fn with_source(
        &self,
        grant: &LeaseGrant,
        source: &RestoreSource,
        writing: bool,
    ) -> Result<LeaseTerm, AdminError> {
        let mut state = self.state();
        let mut refusal = None;
        let mut copy = None;
        let ready = || {
            let checked = usable(&state, source, grant.epoch);
            match checked {
                Ok(snapshot) => copy = Some(snapshot),
                Err(error) => refusal = Some(error),
            }
            copy.is_some()
        };
        let store = self
            .lease
            .restore_if_live(grant, writing, ready)
            .map_err(unavailable)?
            .ok_or(AdminError::Deposed)?;
        if let Some(refusal) = refusal {
            return Err(refusal);
        }
        if let Some(snapshot) = copy.filter(|_| writing) {
            for (name, restored) in snapshot.stores {
                state.stores.insert(
                    name,
                    Store {
                        fence: grant.epoch.get(),
                        rows: restored.rows,
                    },
                );
            }
        }
        Ok(LeaseTerm {
            store,
            epoch: grant.epoch,
        })
    }
}

fn usable(state: &State, source: &RestoreSource, epoch: Epoch) -> Result<Snapshot, AdminError> {
    let snapshot = state
        .sources
        .get(&source.database_url)
        .cloned()
        .ok_or_else(|| AdminError::Source(format!("no source {}", source.database_url)))?;
    if snapshot.version != VERSION {
        return Err(AdminError::Source(format!(
            "{COMPONENT} is version {}, the cell holds {VERSION}",
            snapshot.version
        )));
    }
    if !snapshot.stores.keys().eq(state.stores.keys()) {
        return Err(AdminError::Source("the source holds other stores".into()));
    }
    if snapshot
        .stores
        .values()
        .any(|store| epoch.against(store.fence) == Fenced::Deposed)
    {
        return Err(AdminError::Source(
            "the source is fenced above the grant: it is from another line of this deployment"
                .into(),
        ));
    }
    Ok(snapshot)
}
