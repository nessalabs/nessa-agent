use std::{
    collections::{BTreeMap, HashMap},
    net::IpAddr,
    sync::{Arc, Weak},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use tokio::sync::{watch, Mutex, OwnedMutexGuard};

use super::{Action, Cause, ComputeAudit, ComputeEvent, ComputeProvider, Initiator};
use crate::domain::{
    plan, Command, CommandEnd, ComputeError, Group, GroupName, GroupPlan, GroupRequest, Machine,
    MachineId, MachineSpec, MachineState, Offer, Refusal, Regions, SHORTEST_TIME,
};

pub struct Compute {
    pub(super) provider: Arc<dyn ComputeProvider>,
    audit: Arc<dyn ComputeAudit>,
    places: Mutex<HashMap<GroupName, Weak<Place>>>,
}

struct Place {
    turn: Arc<Mutex<()>>,
    stops: watch::Sender<usize>,
}

struct StopWanted(Arc<Place>);

impl StopWanted {
    fn on(place: Arc<Place>) -> Self {
        place.stops.send_modify(|stops| *stops += 1);
        Self(place)
    }
}

impl Drop for StopWanted {
    fn drop(&mut self) {
        self.0.stops.send_modify(|stops| *stops -= 1);
    }
}

impl Place {
    async fn turn(&self) -> OwnedMutexGuard<()> {
        self.turn.clone().lock_owned().await
    }

    async fn stop_wanted(&self) {
        let mut stops = self.stops.subscribe();
        if stops.wait_for(|stops| *stops > 0).await.is_err() {
            std::future::pending::<()>().await;
        }
    }
}

fn seconds(now: SystemTime) -> u64 {
    now.duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

fn ids(machines: &[Machine]) -> Vec<MachineId> {
    machines.iter().map(|machine| machine.id.clone()).collect()
}

fn grouped(machines: Vec<Machine>) -> BTreeMap<GroupName, Vec<Machine>> {
    let mut groups: BTreeMap<GroupName, Vec<Machine>> = BTreeMap::new();
    for machine in machines {
        groups
            .entry(machine.group.clone())
            .or_default()
            .push(machine);
    }
    for machines in groups.values_mut() {
        machines.sort_by(|one, other| (one.index, &one.id).cmp(&(other.index, &other.id)));
    }
    groups
}

fn region(
    ask: &GroupRequest,
    offers: &[Offer],
    kept: &[Machine],
) -> Result<Option<String>, Refusal> {
    let offer = offers
        .iter()
        .find(|offer| offer.shape == ask.shape)
        .ok_or(Refusal::ShapeNotOffered)?;
    if let Some(first) = kept.first() {
        return Ok(first.region.clone());
    }
    match (&ask.region, &offer.regions) {
        (Some(asked), Regions::WithRoom(regions)) if !regions.contains(asked) => {
            Err(Refusal::NoRoom)
        }
        (Some(asked), _) => Ok(Some(asked.clone())),
        (None, Regions::WithRoom(regions)) => {
            regions.first().cloned().map(Some).ok_or(Refusal::NoRoom)
        }
        (None, Regions::NotTold) => Ok(None),
    }
}

impl Compute {
    pub fn new(provider: Arc<dyn ComputeProvider>, audit: Arc<dyn ComputeAudit>) -> Self {
        Self {
            provider,
            audit,
            places: Mutex::new(HashMap::new()),
        }
    }

    pub async fn offers(&self) -> Result<Vec<Offer>, ComputeError> {
        self.provider.offers().await
    }

    pub async fn groups(&self) -> Result<Vec<Group>, ComputeError> {
        let machines = self.provider.list(None).await?;
        Ok(grouped(machines)
            .into_iter()
            .map(|(name, machines)| Group { name, machines })
            .collect())
    }

    pub async fn group(&self, name: &GroupName) -> Result<Option<Group>, ComputeError> {
        let machines = self.provider.list(Some(name)).await?;
        Ok(grouped(machines).remove(name).map(|machines| Group {
            name: name.clone(),
            machines,
        }))
    }

    pub async fn start(
        &self,
        ask: &GroupRequest,
        by: &Initiator,
        now: SystemTime,
    ) -> Result<Group, ComputeError> {
        if ask.time < SHORTEST_TIME || ask.time > self.provider.longest_time() {
            return Err(Refusal::Time.into());
        }
        plan(ask, &[])?;
        let place = self.place(&ask.name).await;
        let _turn = place.turn().await;
        let found = self.provider.list(Some(&ask.name)).await?;
        if found
            .iter()
            .any(|machine| machine.state == MachineState::Stopping)
        {
            return Err(ComputeError::Unavailable(
                "the group of this name is still stopping".to_owned(),
            ));
        }
        let plan = plan(ask, &found)?;
        let until = seconds(now).saturating_add(ask.time.as_secs());
        let region = if plan.start.is_empty() {
            None
        } else {
            region(ask, &self.provider.offers().await?, &plan.keep)?
        };
        self.record(
            &ask.name,
            by,
            Cause::Asked,
            Action::StartAsked {
                size: ask.size,
                shape: ask.shape.clone(),
                until,
            },
            ids(&plan.keep),
        )
        .await?;
        if !plan.stop.is_empty() {
            self.stop_machines(&ask.name, by, Cause::Duplicate, plan.stop.clone())
                .await?;
        }
        let mut machines = match self.fill(&place, ask, &plan, region, until).await {
            Ok(started) => started,
            Err((cause, started)) => {
                return Err(self.undo(ask, by, &plan, started, cause).await);
            }
        };
        machines.extend(plan.keep);
        machines.sort_by_key(|machine| machine.index);
        self.record(&ask.name, by, Cause::Asked, Action::Started, ids(&machines))
            .await?;
        Ok(Group {
            name: ask.name.clone(),
            machines,
        })
    }

    pub async fn stop(&self, name: &GroupName, by: &Initiator) -> Result<usize, ComputeError> {
        let place = self.place(name).await;
        let _wanted = StopWanted::on(place.clone());
        let _turn = place.turn().await;
        let found = self.provider.list(Some(name)).await?;
        let machines = ids(&found);
        if machines.is_empty() {
            return Ok(0);
        }
        self.stop_machines(name, by, Cause::Asked, machines.clone())
            .await?;
        Ok(machines.len())
    }

    pub async fn stop_expired(
        &self,
        by: &Initiator,
        now: SystemTime,
    ) -> Result<Vec<(GroupName, Result<usize, ComputeError>)>, ComputeError> {
        let now = seconds(now);
        let expired: Vec<Machine> = self
            .provider
            .list(None)
            .await?
            .into_iter()
            .filter(|machine| machine.until <= now && machine.state != MachineState::Stopping)
            .collect();
        let mut ended = Vec::new();
        for (name, machines) in grouped(expired) {
            let place = self.place(&name).await;
            let _turn = place.turn().await;
            let count = machines.len();
            let stopped = self
                .stop_machines(&name, by, Cause::TimeUp, ids(&machines))
                .await;
            ended.push((name, stopped.map(|()| count)));
        }
        Ok(ended)
    }

    pub async fn run(
        &self,
        machine: &Machine,
        command: &Command,
    ) -> Result<CommandEnd, ComputeError> {
        self.provider.run(machine, command).await
    }

    pub async fn private_addresses(
        &self,
        group: &Group,
    ) -> Result<Vec<Option<IpAddr>>, ComputeError> {
        let mut addresses = Vec::with_capacity(group.machines.len());
        for machine in &group.machines {
            addresses.push(self.provider.private_address(machine).await?);
        }
        Ok(addresses)
    }

    pub fn longest_time(&self) -> Duration {
        self.provider.longest_time()
    }

    async fn fill(
        &self,
        place: &Place,
        ask: &GroupRequest,
        plan: &GroupPlan,
        region: Option<String>,
        until: u64,
    ) -> Result<Vec<Machine>, (ComputeError, Vec<Machine>)> {
        let mut started = Vec::with_capacity(plan.start.len());
        for index in &plan.start {
            let spec = MachineSpec {
                group: ask.name.clone(),
                index: *index,
                shape: ask.shape.clone(),
                region: region.clone(),
                image: ask.image.clone(),
                ask: ask.mark(),
                time: ask.time,
                until,
                reachable_by_group: ask.size > 1 && region.is_some(),
            };
            let answer = tokio::select! {
                biased;
                () = place.stop_wanted() => Err(ComputeError::Uncertain(
                    "the group was stopped while it was starting".to_owned(),
                )),
                answer = self.provider.start(&spec) => answer,
            };
            match answer {
                Ok(machine) => started.push(machine),
                Err(cause) => return Err((cause, started)),
            }
        }
        Ok(started)
    }

    async fn undo(
        &self,
        ask: &GroupRequest,
        by: &Initiator,
        plan: &GroupPlan,
        started: Vec<Machine>,
        cause: ComputeError,
    ) -> ComputeError {
        let listed = self.provider.list(Some(&ask.name)).await;
        let mut machines = ids(&started);
        if let Ok(listed) = &listed {
            for machine in listed {
                if plan.start.contains(&machine.index) && !machines.contains(&machine.id) {
                    machines.push(machine.id.clone());
                }
            }
        }
        let stopped = if machines.is_empty() {
            Ok(())
        } else {
            self.stop_machines(&ask.name, by, Cause::StartFailed, machines.clone())
                .await
        };
        let cause = match listed.map(|_| ()).and(stopped) {
            Ok(()) => cause,
            Err(cleanup) => ComputeError::LeftRunning {
                cause: Box::new(cause),
                cleanup: Box::new(cleanup),
            },
        };
        let action = Action::StartFailed(cause.clone());
        match self
            .record(&ask.name, by, Cause::Asked, action, machines)
            .await
        {
            Err(ComputeError::AuditFailed { audit, .. }) => ComputeError::AuditFailed {
                cause: Some(Box::new(cause)),
                audit,
            },
            _ => cause,
        }
    }

    async fn stop_machines(
        &self,
        group: &GroupName,
        by: &Initiator,
        cause: Cause,
        machines: Vec<MachineId>,
    ) -> Result<(), ComputeError> {
        let stopped = self.provider.stop(&machines).await;
        let action = match &stopped {
            Ok(()) => Action::Stopped,
            Err(error) => Action::StopFailed(error.clone()),
        };
        match (
            stopped,
            self.record(group, by, cause, action, machines).await,
        ) {
            (Err(stop), Err(ComputeError::AuditFailed { audit, .. })) => {
                Err(ComputeError::AuditFailed {
                    cause: Some(Box::new(stop)),
                    audit,
                })
            }
            (stopped, recorded) => stopped.and(recorded),
        }
    }

    async fn record(
        &self,
        group: &GroupName,
        by: &Initiator,
        cause: Cause,
        action: Action,
        machines: Vec<MachineId>,
    ) -> Result<(), ComputeError> {
        self.audit
            .record(ComputeEvent {
                cloud: self.provider.cloud(),
                group: group.clone(),
                action,
                cause,
                by: by.clone(),
                machines,
            })
            .await
            .map_err(|audit| ComputeError::AuditFailed { cause: None, audit })
    }

    async fn place(&self, name: &GroupName) -> Arc<Place> {
        let mut places = self.places.lock().await;
        places.retain(|_, place| place.strong_count() > 0);
        if let Some(place) = places.get(name).and_then(Weak::upgrade) {
            return place;
        }
        let place = Arc::new(Place {
            turn: Arc::default(),
            stops: watch::Sender::new(0),
        });
        places.insert(name.clone(), Arc::downgrade(&place));
        place
    }
}
