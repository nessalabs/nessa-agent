use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    net::IpAddr,
    pin::pin,
    sync::{Arc, Weak},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use nessa_timer::clock;
use tokio::sync::{watch, Mutex, OwnedMutexGuard};

use super::{Action, Cause, ComputeAudit, ComputeEvent, ComputeProvider, Initiator};
use crate::domain::{
    plan, Command, CommandEnd, ComputeError, Group, GroupName, GroupPlan, GroupRequest, Machine,
    MachineId, MachineSpec, MachineState, Offer, Refusal, Regions, SHORTEST_TIME,
};

const SETTLE_TIME: Duration = Duration::from_secs(20);

pub struct Compute {
    pub(super) provider: Arc<dyn ComputeProvider>,
    audit: Arc<dyn ComputeAudit>,
    places: Mutex<HashMap<GroupName, Weak<Place>>>,
}

#[derive(Default)]
struct Turn {
    in_doubt: BTreeSet<u16>,
}

impl Turn {
    fn seen(&mut self, listed: &[Machine]) {
        for machine in listed {
            self.in_doubt.remove(&machine.index);
        }
    }
}

struct Place {
    turn: Arc<Mutex<Turn>>,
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
    async fn turn(&self) -> OwnedMutexGuard<Turn> {
        self.turn.clone().lock_owned().await
    }

    fn stopping(&self) -> bool {
        *self.stops.borrow() > 0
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

struct Fill {
    started: Vec<Machine>,
    failed: Option<ComputeError>,
}

pub(super) fn settled<T>(
    done: Result<T, ComputeError>,
    recorded: Result<(), ComputeError>,
) -> Result<T, ComputeError> {
    match (done, recorded) {
        (Err(cause), Err(ComputeError::AuditFailed { audit, .. }))
            if !matches!(cause, ComputeError::AuditFailed { .. }) =>
        {
            Err(ComputeError::AuditFailed {
                cause: Some(Box::new(cause)),
                audit,
            })
        }
        (Ok(done), recorded) => recorded.map(|()| done),
        (Err(cause), _) => Err(cause),
    }
}

pub(super) fn done_unrecorded(recorded: ComputeError, done: &str) -> ComputeError {
    match recorded {
        ComputeError::AuditFailed { cause: None, audit } => ComputeError::AuditFailed {
            cause: Some(Box::new(ComputeError::Uncertain(done.to_owned()))),
            audit,
        },
        other => other,
    }
}

fn stopped_meanwhile() -> ComputeError {
    ComputeError::Uncertain("the group was stopped while it was starting".to_owned())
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
        let began = clock::now();
        let now = || seconds(now + clock::now().duration_since(began));
        let place = self.place(&ask.name).await;
        let mut turn = place.turn().await;
        let found = self.provider.list(Some(&ask.name)).await?;
        turn.seen(&found);
        if found
            .iter()
            .any(|machine| machine.state == MachineState::Stopping)
        {
            return Err(ComputeError::Unavailable(
                "the group of this name is still stopping".to_owned(),
            ));
        }
        if found.iter().any(|machine| machine.until <= now()) {
            return Err(ComputeError::Unavailable(
                "the time of the group of this name is up and it has to end first".to_owned(),
            ));
        }
        let plan = plan(ask, &found)?;
        let until = now().saturating_add(ask.time.as_secs());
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
        let filled = self
            .fill(&place, &mut turn, ask, &plan, region, until)
            .await;
        let failed = match filled.failed {
            Some(failed) => failed,
            None => {
                let mut machines = plan.keep.clone();
                machines.extend(filled.started.iter().cloned());
                machines.sort_by_key(|machine| machine.index);
                let recorded = if machines.iter().any(|machine| machine.until <= now()) {
                    Err(ComputeError::Unavailable(
                        "the time was up before the whole group had started".to_owned(),
                    ))
                } else {
                    self.record(&ask.name, by, Cause::Asked, Action::Started, ids(&machines))
                        .await
                };
                match recorded {
                    Ok(()) => {
                        return Ok(Group {
                            name: ask.name.clone(),
                            machines,
                        })
                    }
                    Err(failed) => failed,
                }
            }
        };
        Err(self
            .undo(ask, by, &plan, &filled.started, failed, &mut turn)
            .await)
    }

    pub async fn stop(&self, name: &GroupName, by: &Initiator) -> Result<usize, ComputeError> {
        let place = self.place(name).await;
        let _wanted = StopWanted::on(place.clone());
        let mut turn = place.turn().await;
        let found = match self.provider.list(Some(name)).await {
            Ok(found) => found,
            Err(error) => {
                let action = Action::StopFailed(error.clone());
                let recorded = self
                    .record(name, by, Cause::Asked, action, Vec::new())
                    .await;
                return settled(Err(error), recorded);
            }
        };
        turn.seen(&found);
        let machines = ids(&found);
        if !machines.is_empty() {
            self.stop_machines(name, by, Cause::Asked, machines.clone())
                .await?;
        }
        if !std::mem::take(&mut turn.in_doubt).is_empty() {
            return Err(ComputeError::Uncertain(
                "a machine asked for just before the stop may still appear; stop again".to_owned(),
            ));
        }
        Ok(machines.len())
    }

    pub async fn stop_expired(
        &self,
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
            let count = machines.len();
            let stopped = self
                .stop_machines(&name, &Initiator::Nessa, Cause::TimeUp, ids(&machines))
                .await;
            ended.push((name, stopped.map(|()| count)));
        }
        Ok(ended)
    }

    pub async fn run(
        &self,
        machine: &Machine,
        command: &Command,
        by: &Initiator,
    ) -> Result<CommandEnd, ComputeError> {
        self.record_on(machine, by, Action::CommandAsked).await?;
        let ran = self.provider.run(machine, command).await;
        let action = match &ran {
            Ok(end) => Action::CommandEnded(end.code),
            Err(error) => Action::CommandFailed(error.clone()),
        };
        let recorded = self
            .record_on(machine, by, action)
            .await
            .map_err(|error| done_unrecorded(error, "the command ran and ended"));
        settled(ran, recorded)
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
        turn: &mut Turn,
        ask: &GroupRequest,
        plan: &GroupPlan,
        region: Option<String>,
        until: u64,
    ) -> Fill {
        let mut started = Vec::with_capacity(plan.start.len());
        for index in &plan.start {
            if place.stopping() {
                return Fill {
                    started,
                    failed: Some(stopped_meanwhile()),
                };
            }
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
            let mut newly = turn.in_doubt.insert(*index);
            let mut starting = pin!(self.provider.start(&spec));
            let answer = tokio::select! {
                biased;
                () = place.stop_wanted() => clock::timeout(SETTLE_TIME, starting)
                    .await
                    .unwrap_or_else(|_| Err(stopped_meanwhile())),
                answer = &mut starting => answer,
            };
            newly &= !matches!(answer, Err(ComputeError::Uncertain(_)));
            if newly {
                turn.in_doubt.remove(index);
            }
            match answer {
                Ok(machine) => started.push(machine),
                Err(cause) => {
                    return Fill {
                        started,
                        failed: Some(cause),
                    };
                }
            }
        }
        Fill {
            started,
            failed: None,
        }
    }

    async fn undo(
        &self,
        ask: &GroupRequest,
        by: &Initiator,
        plan: &GroupPlan,
        started: &[Machine],
        cause: ComputeError,
        turn: &mut Turn,
    ) -> ComputeError {
        let listed = self.provider.list(Some(&ask.name)).await;
        let mut machines = ids(started);
        let mut left = None;
        match &listed {
            Ok(listed) => {
                for machine in listed {
                    if plan.start.contains(&machine.index) && !machines.contains(&machine.id) {
                        machines.push(machine.id.clone());
                    }
                }
                turn.seen(listed);
                if !turn.in_doubt.is_empty() {
                    left = Some(ComputeError::Uncertain(
                        "the last machine asked for may still appear".to_owned(),
                    ));
                }
            }
            Err(error) => left = Some(error.clone()),
        }
        let mut unrecorded = Ok(());
        if !machines.is_empty() {
            let stopped = self
                .stop_machines(&ask.name, by, Cause::StartFailed, machines.clone())
                .await;
            match stopped {
                Err(error @ ComputeError::AuditFailed { cause: None, .. }) => {
                    unrecorded = Err(error);
                }
                Err(error) => left = Some(error),
                Ok(()) => {}
            }
        }
        let cause = match left {
            None => cause,
            Some(cleanup) => ComputeError::LeftRunning {
                cause: Box::new(cause),
                cleanup: Box::new(cleanup),
            },
        };
        let action = Action::StartFailed(cause.clone());
        let recorded = self
            .record(&ask.name, by, Cause::Asked, action, machines)
            .await;
        match settled::<()>(Err(cause.clone()), unrecorded.and(recorded)) {
            Err(error) => error,
            Ok(()) => cause,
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
        let recorded = self.record(group, by, cause, action, machines).await;
        settled(stopped, recorded)
    }

    pub(super) async fn record_on(
        &self,
        machine: &Machine,
        by: &Initiator,
        action: Action,
    ) -> Result<(), ComputeError> {
        let machines = vec![machine.id.clone()];
        self.record(&machine.group, by, Cause::Asked, action, machines)
            .await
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
