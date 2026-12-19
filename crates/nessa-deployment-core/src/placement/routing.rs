use super::{HostName, PlacementEpoch, RouteKeyCore};
use crate::{CellId, DeploymentId, RelayAddress, SlotId};
use std::collections::BTreeMap;

pub type RouteAddress = RelayAddress;

pub const MAX_CELL_REPLICAS: usize = 1024;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReplicaWeightCore<S, A> {
    pub replica: S,
    pub address: A,
    pub weight: u16,
}

pub type ReplicaWeight = ReplicaWeightCore<SlotId, RouteAddress>;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CellPlacementCore<C, S, A> {
    pub cell: C,
    pub epoch: PlacementEpoch,
    pub replicas: Vec<ReplicaWeightCore<S, A>>,
}

pub type CellPlacement = CellPlacementCore<CellId, SlotId, RouteAddress>;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeploymentPlacementCore<D, C> {
    pub deployment: D,
    pub cell: C,
    pub epoch: PlacementEpoch,
}

pub type DeploymentPlacement = DeploymentPlacementCore<DeploymentId, CellId>;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PlacementUpdateCore<D, C, S, A, H> {
    Deployment(DeploymentPlacementCore<D, C>),
    Removed {
        deployment: D,
        epoch: PlacementEpoch,
    },
    Cell(CellPlacementCore<C, S, A>),
    Key {
        key: RouteKeyCore<D, H>,
        deployment: D,
    },
}

pub type PlacementUpdate =
    PlacementUpdateCore<DeploymentId, CellId, SlotId, RouteAddress, HostName>;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PlacementSnapshotCore<D, C, S, A, H> {
    pub deployments: BTreeMap<D, DeploymentPlacementCore<D, C>>,
    pub removed: BTreeMap<D, PlacementEpoch>,
    pub cells: BTreeMap<C, CellPlacementCore<C, S, A>>,
    pub keys: BTreeMap<RouteKeyCore<D, H>, D>,
}

impl<D, C, S, A, H> Default for PlacementSnapshotCore<D, C, S, A, H> {
    fn default() -> Self {
        Self {
            deployments: BTreeMap::new(),
            removed: BTreeMap::new(),
            cells: BTreeMap::new(),
            keys: BTreeMap::new(),
        }
    }
}

pub type PlacementSnapshot =
    PlacementSnapshotCore<DeploymentId, CellId, SlotId, RouteAddress, HostName>;

impl<D, C, S, A, H> PlacementSnapshotCore<D, C, S, A, H>
where
    D: Ord,
    H: Ord,
{
    pub fn deployment_epoch(&self, deployment: &D) -> Option<PlacementEpoch> {
        self.deployments
            .get(deployment)
            .map(|placed| placed.epoch)
            .or_else(|| self.removed.get(deployment).copied())
    }

    pub fn deployment_for<'a>(&'a self, key: &'a RouteKeyCore<D, H>) -> Option<&'a D> {
        match key {
            RouteKeyCore::Deployment(deployment) => Some(deployment),
            bound => self.keys.get(bound),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RouteDecisionCore<C, S> {
    Forward { cell: C, replica: S },
    UnknownHost,
    NoReplica,
}

pub type RouteDecision = RouteDecisionCore<CellId, SlotId>;

/// Returns `true` iff `incoming` strictly advances past `known`.
pub fn should_apply_epoch(known: Option<PlacementEpoch>, incoming: PlacementEpoch) -> bool {
    known < Some(incoming)
}

/// Pure single-deployment fencing state modeling the disjoint `deployments`/`removed` invariant.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum DeploymentFencing<C> {
    #[default]
    Unseen,
    Placed {
        cell: C,
        epoch: PlacementEpoch,
    },
    Removed {
        epoch: PlacementEpoch,
    },
}

impl<C> DeploymentFencing<C> {
    pub fn epoch(&self) -> Option<PlacementEpoch> {
        match self {
            Self::Unseen => None,
            Self::Placed { epoch, .. } | Self::Removed { epoch } => Some(*epoch),
        }
    }

    pub fn apply_placed(&mut self, cell: C, epoch: PlacementEpoch) -> bool {
        if !should_apply_epoch(self.epoch(), epoch) {
            return false;
        }
        *self = Self::Placed { cell, epoch };
        true
    }

    pub fn apply_removed(&mut self, epoch: PlacementEpoch) -> bool {
        if !should_apply_epoch(self.epoch(), epoch) {
            return false;
        }
        *self = Self::Removed { epoch };
        true
    }
}

/// Selects an index in `items` proportional to each item's `u16` weight, or `None` if total weight is 0.
pub fn select_weighted_by<T>(
    items: &[T],
    weight_of: impl Fn(&T) -> u16,
    pick: u64,
) -> Option<usize> {
    let total = items
        .iter()
        .fold(0u64, |acc, item| acc.saturating_add(u64::from(weight_of(item))));
    if total == 0 {
        return None;
    }
    let mut point = pick % total;
    for (index, item) in items.iter().enumerate() {
        let weight = u64::from(weight_of(item));
        if point < weight {
            return Some(index);
        }
        point -= weight;
    }
    None
}

/// Selects an index in `weights` proportional to its weight, or `None` if total weight is 0.
pub fn select_weighted_index(weights: &[u16], pick: u64) -> Option<usize> {
    select_weighted_by(weights, |&weight| weight, pick)
}

pub fn route<D, C, S, A, H>(
    cache: &PlacementSnapshotCore<D, C, S, A, H>,
    key: &RouteKeyCore<D, H>,
    pick: u64,
) -> RouteDecisionCore<C, S>
where
    D: Ord,
    C: Clone + Ord,
    S: Clone,
    H: Ord,
{
    let placed = cache
        .deployment_for(key)
        .and_then(|deployment| cache.deployments.get(deployment));
    let Some(placed) = placed else {
        return RouteDecisionCore::UnknownHost;
    };
    let Some(cell) = cache.cells.get(&placed.cell) else {
        return RouteDecisionCore::NoReplica;
    };
    let Some(index) = select_weighted_by(&cell.replicas, |one| one.weight, pick) else {
        return RouteDecisionCore::NoReplica;
    };
    RouteDecisionCore::Forward {
        cell: cell.cell.clone(),
        replica: cell.replicas[index].replica.clone(),
    }
}

pub fn apply<D, C, S, A, H>(
    cache: &mut PlacementSnapshotCore<D, C, S, A, H>,
    update: PlacementUpdateCore<D, C, S, A, H>,
) -> bool
where
    D: Clone + Ord,
    C: Clone + Ord,
    H: Ord,
{
    match update {
        PlacementUpdateCore::Deployment(placed) => {
            if !should_apply_epoch(cache.deployment_epoch(&placed.deployment), placed.epoch) {
                return false;
            }
            cache.removed.remove(&placed.deployment);
            cache.deployments.insert(placed.deployment.clone(), placed);
            true
        }
        PlacementUpdateCore::Removed { deployment, epoch } => {
            if !should_apply_epoch(cache.deployment_epoch(&deployment), epoch) {
                return false;
            }
            cache.deployments.remove(&deployment);
            cache.removed.insert(deployment, epoch);
            true
        }
        PlacementUpdateCore::Cell(cell) => {
            let known = cache.cells.get(&cell.cell).map(|known| known.epoch);
            if !should_apply_epoch(known, cell.epoch) {
                return false;
            }
            cache.cells.insert(cell.cell.clone(), cell);
            true
        }
        PlacementUpdateCore::Key { key, deployment } => {
            if matches!(key, RouteKeyCore::Deployment(_)) || cache.keys.contains_key(&key) {
                return false;
            }
            cache.keys.insert(key, deployment);
            true
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::placement::RouteKey;

    fn epoch(value: u64) -> PlacementEpoch {
        PlacementEpoch::new(value).unwrap()
    }

    fn deployment(id: &str) -> DeploymentId {
        DeploymentId::new(id).unwrap()
    }

    fn cell_id(id: &str) -> CellId {
        CellId::new(id).unwrap()
    }

    fn placed(id: &str, cell: &str, at: u64) -> PlacementUpdate {
        PlacementUpdate::Deployment(DeploymentPlacement {
            deployment: deployment(id),
            cell: cell_id(cell),
            epoch: epoch(at),
        })
    }

    fn removed(id: &str, at: u64) -> PlacementUpdate {
        PlacementUpdate::Removed {
            deployment: deployment(id),
            epoch: epoch(at),
        }
    }

    fn cell(id: &str, at: u64, weights: &[(&str, u16)]) -> PlacementUpdate {
        PlacementUpdate::Cell(CellPlacement {
            cell: cell_id(id),
            epoch: epoch(at),
            replicas: weights
                .iter()
                .map(|(slot, weight)| ReplicaWeight {
                    replica: SlotId::new(*slot).unwrap(),
                    address: RouteAddress::new("10.0.0.1:7443").unwrap(),
                    weight: *weight,
                })
                .collect(),
        })
    }

    fn alias(host: &str, id: &str) -> PlacementUpdate {
        PlacementUpdate::Key {
            key: RouteKey::Host(HostName::new(host).unwrap()),
            deployment: deployment(id),
        }
    }

    fn folded(updates: &[PlacementUpdate]) -> PlacementSnapshot {
        let mut cache = PlacementSnapshot::default();
        for update in updates {
            apply(&mut cache, update.clone());
        }
        cache
    }

    fn newest(updates: &[PlacementUpdate]) -> PlacementSnapshot {
        let mut expected = PlacementSnapshot::default();
        let mut deployments: BTreeMap<DeploymentId, &PlacementUpdate> = BTreeMap::new();
        let at = |update: &PlacementUpdate| match update {
            PlacementUpdate::Deployment(placed) => placed.epoch,
            PlacementUpdate::Removed { epoch, .. } => *epoch,
            PlacementUpdate::Cell(cell) => cell.epoch,
            PlacementUpdate::Key { .. } => PlacementEpoch::FIRST,
        };
        for update in updates {
            match update {
                PlacementUpdate::Deployment(DeploymentPlacement { deployment, .. })
                | PlacementUpdate::Removed { deployment, .. } => {
                    let known = deployments.entry(deployment.clone()).or_insert(update);
                    if at(update) > at(known) {
                        *known = update;
                    }
                }
                PlacementUpdate::Cell(cell) => {
                    let known = expected
                        .cells
                        .entry(cell.cell.clone())
                        .or_insert_with(|| cell.clone());
                    if cell.epoch > known.epoch {
                        *known = cell.clone();
                    }
                }
                PlacementUpdate::Key { key, deployment } => {
                    expected.keys.insert(key.clone(), deployment.clone());
                }
            }
        }
        for (id, update) in deployments {
            match update {
                PlacementUpdate::Deployment(placed) => {
                    expected.deployments.insert(id, placed.clone());
                }
                PlacementUpdate::Removed { epoch, .. } => {
                    expected.removed.insert(id, *epoch);
                }
                _ => unreachable!(),
            }
        }
        expected
    }

    fn orders(items: &[PlacementUpdate], visit: &mut dyn FnMut(&[PlacementUpdate])) {
        fn walk(
            rest: &mut Vec<PlacementUpdate>,
            taken: &mut Vec<PlacementUpdate>,
            visit: &mut dyn FnMut(&[PlacementUpdate]),
        ) {
            if rest.is_empty() {
                visit(taken);
                return;
            }
            for index in 0..rest.len() {
                let item = rest.remove(index);
                taken.push(item);
                walk(rest, taken, visit);
                let item = taken.pop().unwrap();
                rest.insert(index, item);
            }
        }
        walk(&mut items.to_vec(), &mut Vec::new(), visit);
    }

    #[test]
    fn any_order_and_any_redelivery_of_a_history_leaves_its_newest_facts() {
        let history = [
            placed("acme", "eu1", 3),
            removed("acme", 5),
            placed("acme", "us1", 8),
            placed("beta", "eu1", 4),
            cell("eu1", 1, &[("a", 0)]),
            cell("eu1", 6, &[("a", 100), ("b", 0)]),
            alias("chat.acme.com", "acme"),
        ];
        let mut sequences = 0u32;
        for mask in 0u32..(1 << history.len()) {
            let subset: Vec<PlacementUpdate> = history
                .iter()
                .enumerate()
                .filter(|(index, _)| mask & (1 << index) != 0)
                .map(|(_, update)| update.clone())
                .collect();
            let expected = newest(&subset);
            orders(&subset, &mut |order| {
                sequences += 1;
                let mut cache = folded(order);
                assert_eq!(cache, expected, "{order:?}");
                for update in order.iter().rev() {
                    assert!(!apply(&mut cache, update.clone()), "redelivered {update:?}");
                }
                assert_eq!(cache, expected, "after redelivery of {order:?}");
                assert!(cache
                    .deployments
                    .keys()
                    .all(|id| !cache.removed.contains_key(id)));
            });
        }
        assert_eq!(sequences, 13_700);
    }

    #[test]
    fn apply_says_whether_the_cache_moved() {
        let mut cache = PlacementSnapshot::default();
        assert!(apply(&mut cache, placed("acme", "eu1", 3)));
        assert!(!apply(&mut cache, placed("acme", "us1", 3)));
        assert!(!apply(&mut cache, removed("acme", 3)));
        assert!(!apply(&mut cache, removed("acme", 2)));
        assert!(apply(&mut cache, removed("acme", 4)));
        assert!(!apply(&mut cache, placed("acme", "eu1", 4)));
        assert!(apply(&mut cache, placed("acme", "eu1", 5)));
        assert!(apply(&mut cache, alias("chat.acme.com", "acme")));
        assert!(!apply(&mut cache, alias("chat.acme.com", "beta")));
        assert_eq!(
            cache.keys.values().collect::<Vec<_>>(),
            [&deployment("acme")]
        );
        assert!(!apply(
            &mut cache,
            PlacementUpdate::Key {
                key: RouteKey::Deployment(deployment("beta")),
                deployment: deployment("acme"),
            }
        ));
    }

    #[test]
    fn every_pick_lands_on_a_replica_in_proportion_to_its_weight() {
        let cache = folded(&[
            placed("acme", "eu1", 2),
            cell("eu1", 1, &[("a", 3), ("b", 0), ("c", 1), ("d", 65_535)]),
        ]);
        let key = RouteKey::Deployment(deployment("acme"));
        let mut counts: BTreeMap<String, u64> = BTreeMap::new();
        let total = 3 + 1 + 65_535u64;
        for pick in 0..total * 2 {
            let RouteDecision::Forward { cell, replica } = route(&cache, &key, pick) else {
                panic!("pick {pick} found no replica");
            };
            assert_eq!(cell, cell_id("eu1"));
            *counts.entry(replica.as_str().to_owned()).or_default() += 1;
        }
        let expected: BTreeMap<String, u64> = [("a", 6), ("c", 2), ("d", 131_070)]
            .into_iter()
            .map(|(slot, count)| (slot.to_owned(), count))
            .collect();
        assert_eq!(counts, expected);
        assert!(matches!(
            route(&cache, &key, u64::MAX),
            RouteDecision::Forward { .. }
        ));
    }

    #[test]
    fn a_key_routes_only_to_a_placed_deployment_with_a_weighted_replica() {
        let key = |id: &str| RouteKey::Deployment(deployment(id));
        let host = RouteKey::Host(HostName::new("chat.acme.com").unwrap());
        let native = RouteKey::NativeKey([7; 32]);
        let mut cache = folded(&[placed("acme", "eu1", 2), alias("chat.acme.com", "acme")]);
        assert_eq!(route(&cache, &key("beta"), 0), RouteDecision::UnknownHost);
        assert_eq!(route(&cache, &native, 0), RouteDecision::UnknownHost);
        assert_eq!(route(&cache, &key("acme"), 0), RouteDecision::NoReplica);
        apply(&mut cache, cell("eu1", 3, &[("a", 0), ("b", 0)]));
        assert_eq!(route(&cache, &host, 9), RouteDecision::NoReplica);
        apply(&mut cache, cell("eu1", 4, &[("a", 0), ("b", 1)]));
        let forward = RouteDecision::Forward {
            cell: cell_id("eu1"),
            replica: SlotId::new("b").unwrap(),
        };
        assert_eq!(route(&cache, &host, 9), forward);
        assert_eq!(route(&cache, &key("acme"), 0), forward);
        apply(&mut cache, removed("acme", 5));
        assert_eq!(route(&cache, &host, 9), RouteDecision::UnknownHost);
        assert_eq!(route(&cache, &key("acme"), 0), RouteDecision::UnknownHost);
    }
}
