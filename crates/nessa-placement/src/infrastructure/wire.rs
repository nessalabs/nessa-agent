use crate::{
    CellPlacement, DeploymentPlacement, HostName, PlacementEpoch, PlacementSnapshot,
    PlacementUpdate, ReplicaWeight, RouteAddress, RouteDecision, RouteKey,
};
use nessa_deployment::{CellId, DeploymentId, SlotId};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WireError(pub String);

impl std::fmt::Display for WireError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "placement wire: {}", self.0)
    }
}

impl std::error::Error for WireError {}

fn bad(error: impl std::fmt::Display) -> WireError {
    WireError(error.to_string())
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum WireKey {
    Deployment { deployment: String },
    Host { host: String },
    Native { key: String },
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WireReplica {
    pub replica: String,
    pub address: String,
    pub weight: u16,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WireDeployment {
    pub deployment: String,
    pub cell: String,
    pub epoch: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WireRemoved {
    pub deployment: String,
    pub epoch: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WireCell {
    pub cell: String,
    pub epoch: String,
    pub replicas: Vec<WireReplica>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WireBinding {
    pub key: WireKey,
    pub deployment: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum WireUpdate {
    Deployment {
        deployment: String,
        cell: String,
        epoch: String,
    },
    Removed {
        deployment: String,
        epoch: String,
    },
    Cell {
        cell: String,
        epoch: String,
        replicas: Vec<WireReplica>,
    },
    Key {
        key: WireKey,
        deployment: String,
    },
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WireSnapshot {
    pub deployments: Vec<WireDeployment>,
    pub removed: Vec<WireRemoved>,
    pub cells: Vec<WireCell>,
    pub keys: Vec<WireBinding>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum WireDecision {
    Forward { cell: String, replica: String },
    UnknownHost {},
    NoReplica {},
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WireResolveRequest {
    pub key: WireKey,
    pub at_least: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WireResolveResponse {
    #[serde(deserialize_with = "nullable")]
    pub placement: Option<WireDeployment>,
}

fn nullable<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::deserialize(deserializer)
}

fn epoch(text: &str) -> Result<PlacementEpoch, WireError> {
    PlacementEpoch::parse(text).map_err(bad)
}

fn deployment(text: &str) -> Result<DeploymentId, WireError> {
    DeploymentId::new(text).map_err(bad)
}

fn cell_id(text: &str) -> Result<CellId, WireError> {
    CellId::new(text).map_err(bad)
}

impl From<&RouteKey> for WireKey {
    fn from(key: &RouteKey) -> Self {
        match key {
            RouteKey::Deployment(id) => Self::Deployment {
                deployment: id.as_str().to_owned(),
            },
            RouteKey::Host(host) => Self::Host {
                host: host.as_str().to_owned(),
            },
            RouteKey::NativeKey(key) => Self::Native {
                key: RouteKey::native_text(key),
            },
        }
    }
}

impl TryFrom<&WireKey> for RouteKey {
    type Error = WireError;

    fn try_from(key: &WireKey) -> Result<Self, WireError> {
        Ok(match key {
            WireKey::Deployment { deployment: id } => Self::Deployment(deployment(id)?),
            WireKey::Host { host } => Self::Host(HostName::new(host.as_str()).map_err(bad)?),
            WireKey::Native { key } => Self::NativeKey(RouteKey::native_bytes(key).map_err(bad)?),
        })
    }
}

impl From<&DeploymentPlacement> for WireDeployment {
    fn from(placed: &DeploymentPlacement) -> Self {
        Self {
            deployment: placed.deployment.as_str().to_owned(),
            cell: placed.cell.as_str().to_owned(),
            epoch: placed.epoch.to_string(),
        }
    }
}

impl TryFrom<&WireDeployment> for DeploymentPlacement {
    type Error = WireError;

    fn try_from(placed: &WireDeployment) -> Result<Self, WireError> {
        Ok(Self {
            deployment: deployment(&placed.deployment)?,
            cell: cell_id(&placed.cell)?,
            epoch: epoch(&placed.epoch)?,
        })
    }
}

impl From<&CellPlacement> for WireCell {
    fn from(cell: &CellPlacement) -> Self {
        Self {
            cell: cell.cell.as_str().to_owned(),
            epoch: cell.epoch.to_string(),
            replicas: cell
                .replicas
                .iter()
                .map(|one| WireReplica {
                    replica: one.replica.as_str().to_owned(),
                    address: one.address.as_str().to_owned(),
                    weight: one.weight,
                })
                .collect(),
        }
    }
}

impl TryFrom<&WireCell> for CellPlacement {
    type Error = WireError;

    fn try_from(cell: &WireCell) -> Result<Self, WireError> {
        if cell.replicas.len() > crate::MAX_CELL_REPLICAS {
            return Err(WireError("a cell has at most 1024 replicas".into()));
        }
        let mut replicas: Vec<ReplicaWeight> = Vec::with_capacity(cell.replicas.len());
        for one in &cell.replicas {
            let replica = SlotId::new(one.replica.as_str()).map_err(bad)?;
            if replicas.iter().any(|known| known.replica == replica) {
                return Err(bad(crate::PlacementValueError::DuplicateReplica));
            }
            replicas.push(ReplicaWeight {
                replica,
                address: RouteAddress::new(one.address.as_str()).map_err(bad)?,
                weight: one.weight,
            });
        }
        Ok(Self {
            cell: cell_id(&cell.cell)?,
            epoch: epoch(&cell.epoch)?,
            replicas,
        })
    }
}

impl From<&PlacementUpdate> for WireUpdate {
    fn from(update: &PlacementUpdate) -> Self {
        match update {
            PlacementUpdate::Deployment(placed) => {
                let WireDeployment {
                    deployment,
                    cell,
                    epoch,
                } = placed.into();
                Self::Deployment {
                    deployment,
                    cell,
                    epoch,
                }
            }
            PlacementUpdate::Removed { deployment, epoch } => Self::Removed {
                deployment: deployment.as_str().to_owned(),
                epoch: epoch.to_string(),
            },
            PlacementUpdate::Cell(cell) => {
                let WireCell {
                    cell,
                    epoch,
                    replicas,
                } = cell.into();
                Self::Cell {
                    cell,
                    epoch,
                    replicas,
                }
            }
            PlacementUpdate::Key { key, deployment } => Self::Key {
                key: key.into(),
                deployment: deployment.as_str().to_owned(),
            },
        }
    }
}

impl TryFrom<&WireUpdate> for PlacementUpdate {
    type Error = WireError;

    fn try_from(update: &WireUpdate) -> Result<Self, WireError> {
        Ok(match update {
            WireUpdate::Deployment {
                deployment: id,
                cell,
                epoch: at,
            } => Self::Deployment(DeploymentPlacement {
                deployment: deployment(id)?,
                cell: cell_id(cell)?,
                epoch: epoch(at)?,
            }),
            WireUpdate::Removed {
                deployment: id,
                epoch: at,
            } => Self::Removed {
                deployment: deployment(id)?,
                epoch: epoch(at)?,
            },
            WireUpdate::Cell {
                cell,
                epoch,
                replicas,
            } => Self::Cell(
                (&WireCell {
                    cell: cell.clone(),
                    epoch: epoch.clone(),
                    replicas: replicas.clone(),
                })
                    .try_into()?,
            ),
            WireUpdate::Key {
                key,
                deployment: id,
            } => {
                let key: RouteKey = key.try_into()?;
                if matches!(key, RouteKey::Deployment(_)) {
                    return Err(WireError("a deployment's own name is never bound".into()));
                }
                Self::Key {
                    key,
                    deployment: deployment(id)?,
                }
            }
        })
    }
}

impl From<&PlacementSnapshot> for WireSnapshot {
    fn from(snapshot: &PlacementSnapshot) -> Self {
        Self {
            deployments: snapshot.deployments.values().map(Into::into).collect(),
            removed: snapshot
                .removed
                .iter()
                .map(|(id, epoch)| WireRemoved {
                    deployment: id.as_str().to_owned(),
                    epoch: epoch.to_string(),
                })
                .collect(),
            cells: snapshot.cells.values().map(Into::into).collect(),
            keys: snapshot
                .keys
                .iter()
                .map(|(key, id)| WireBinding {
                    key: key.into(),
                    deployment: id.as_str().to_owned(),
                })
                .collect(),
        }
    }
}

impl TryFrom<&WireSnapshot> for PlacementSnapshot {
    type Error = WireError;

    fn try_from(wire: &WireSnapshot) -> Result<Self, WireError> {
        let mut snapshot = Self::default();
        let once = |fresh: bool| {
            fresh
                .then_some(())
                .ok_or_else(|| WireError("a snapshot names each thing once".into()))
        };
        for placed in &wire.deployments {
            let placed: DeploymentPlacement = placed.try_into()?;
            once(
                snapshot
                    .deployments
                    .insert(placed.deployment.clone(), placed)
                    .is_none(),
            )?;
        }
        for gone in &wire.removed {
            let id = deployment(&gone.deployment)?;
            once(!snapshot.deployments.contains_key(&id))?;
            once(snapshot.removed.insert(id, epoch(&gone.epoch)?).is_none())?;
        }
        for cell in &wire.cells {
            let cell: CellPlacement = cell.try_into()?;
            once(snapshot.cells.insert(cell.cell.clone(), cell).is_none())?;
        }
        for binding in &wire.keys {
            let key: RouteKey = (&binding.key).try_into()?;
            once(!matches!(key, RouteKey::Deployment(_)))?;
            once(
                snapshot
                    .keys
                    .insert(key, deployment(&binding.deployment)?)
                    .is_none(),
            )?;
        }
        Ok(snapshot)
    }
}

impl From<&RouteDecision> for WireDecision {
    fn from(decision: &RouteDecision) -> Self {
        match decision {
            RouteDecision::Forward { cell, replica } => Self::Forward {
                cell: cell.as_str().to_owned(),
                replica: replica.as_str().to_owned(),
            },
            RouteDecision::UnknownHost => Self::UnknownHost {},
            RouteDecision::NoReplica => Self::NoReplica {},
        }
    }
}

impl TryFrom<&WireDecision> for RouteDecision {
    type Error = WireError;

    fn try_from(decision: &WireDecision) -> Result<Self, WireError> {
        Ok(match decision {
            WireDecision::Forward { cell, replica } => Self::Forward {
                cell: cell_id(cell)?,
                replica: SlotId::new(replica.as_str()).map_err(bad)?,
            },
            WireDecision::UnknownHost {} => Self::UnknownHost,
            WireDecision::NoReplica {} => Self::NoReplica,
        })
    }
}

const REWRITTEN_BY_THE_PARSER: &str = "$serde_json::private::RawValue";

fn shaped<T: DeserializeOwned>(def: &str, text: &str) -> Result<T, WireError> {
    if text.contains(REWRITTEN_BY_THE_PARSER) {
        return Err(WireError("a reserved name".into()));
    }
    let value: Value = serde_json::from_str(text).map_err(bad)?;
    super::schema::router().accepts(def, &value).map_err(bad)?;
    serde_json::from_value(value).map_err(bad)
}

pub fn decode_key(text: &str) -> Result<RouteKey, WireError> {
    (&shaped::<WireKey>("RouteKey", text)?).try_into()
}

pub fn decode_update(text: &str) -> Result<PlacementUpdate, WireError> {
    (&shaped::<WireUpdate>("PlacementUpdate", text)?).try_into()
}

pub fn decode_snapshot(text: &str) -> Result<PlacementSnapshot, WireError> {
    (&shaped::<WireSnapshot>("PlacementSnapshot", text)?).try_into()
}

pub fn decode_decision(text: &str) -> Result<RouteDecision, WireError> {
    (&shaped::<WireDecision>("RouteDecision", text)?).try_into()
}

pub fn decode_resolve_request(text: &str) -> Result<(RouteKey, PlacementEpoch), WireError> {
    let request = shaped::<WireResolveRequest>("ResolveRequest", text)?;
    Ok(((&request.key).try_into()?, epoch(&request.at_least)?))
}

pub fn decode_resolve_response(text: &str) -> Result<Option<DeploymentPlacement>, WireError> {
    shaped::<WireResolveResponse>("ResolveResponse", text)?
        .placement
        .as_ref()
        .map(TryInto::try_into)
        .transpose()
}
