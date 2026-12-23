use std::{
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use nessa_compute::{
    application::{Action, Cause, Compute, ComputeProvider, Initiator},
    domain::{
        ComputeError, GroupName, GroupRequest, MachineId, MachineSpec, MachineState, Refusal,
    },
    infrastructure::memory::{Fault, MemoryAudit, MemoryProvider, REGION, SHAPE},
};

struct World {
    provider: Arc<MemoryProvider>,
    audit: Arc<MemoryAudit>,
    compute: Compute,
}

fn world() -> World {
    let provider = Arc::new(MemoryProvider::new(std::env::temp_dir()));
    let audit = Arc::new(MemoryAudit::default());
    World {
        compute: Compute::new(provider.clone(), audit.clone()),
        provider,
        audit,
    }
}

fn ask(name: &str, size: u16) -> GroupRequest {
    GroupRequest {
        name: GroupName::parse(name).unwrap(),
        size,
        shape: SHAPE.to_owned(),
        region: None,
        image: None,
        time: Duration::from_secs(600),
    }
}

fn at(seconds: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(seconds)
}

fn by() -> Initiator {
    Initiator("saurav".to_owned())
}

impl World {
    fn indexes(&self) -> Vec<u16> {
        let mut indexes: Vec<u16> = self
            .provider
            .machines()
            .iter()
            .map(|machine| machine.index)
            .collect();
        indexes.sort_unstable();
        indexes
    }

    fn count(&self, call: &str) -> usize {
        self.provider
            .calls()
            .iter()
            .filter(|made| **made == call)
            .count()
    }
}

#[tokio::test]
async fn spec_compute_001_a_group_starts_whole_with_its_time_limit() {
    let world = world();
    let group = world
        .compute
        .start(&ask("sweep", 3), &by(), at(1_000))
        .await
        .unwrap();
    assert!(group.ready());
    assert_eq!(world.indexes(), [0, 1, 2]);
    for machine in &group.machines {
        assert_eq!(machine.until, 1_600);
        assert_eq!(machine.region.as_deref(), Some(REGION));
    }
    let events = world.audit.events();
    assert_eq!(events.len(), 2);
    assert_eq!(
        events[0].action,
        Action::StartAsked {
            size: 3,
            shape: SHAPE.to_owned(),
            until: 1_600
        }
    );
    assert_eq!(events[1].action, Action::Started);
    assert_eq!(events[1].machines.len(), 3);
    assert!(events.iter().all(|event| event.by == by()));
}

#[tokio::test]
async fn spec_compute_002_asking_again_answers_the_same_group() {
    let world = world();
    let first = world
        .compute
        .start(&ask("sweep", 2), &by(), at(0))
        .await
        .unwrap();
    let again = world
        .compute
        .start(&ask("sweep", 2), &by(), at(50))
        .await
        .unwrap();
    assert_eq!(first, again);
    assert_eq!(world.count("start"), 2);
    let mut other = ask("sweep", 2);
    other.image = Some("other".to_owned());
    assert_eq!(
        world.compute.start(&other, &by(), at(50)).await,
        Err(Refusal::GroupDiffers.into())
    );
}

#[tokio::test]
async fn spec_compute_002_racing_starts_make_one_group() {
    let world = Arc::new(world());
    let starts: Vec<_> = (0..4)
        .map(|_| {
            let world = world.clone();
            tokio::spawn(async move { world.compute.start(&ask("sweep", 3), &by(), at(0)).await })
        })
        .collect();
    for start in starts {
        assert_eq!(start.await.unwrap().unwrap().machines.len(), 3);
    }
    assert_eq!(world.indexes(), [0, 1, 2]);
    assert_eq!(world.count("start"), 3);
}

#[tokio::test]
async fn spec_compute_002_a_machine_found_twice_is_stopped_once() {
    let world = world();
    world
        .compute
        .start(&ask("sweep", 1), &by(), at(0))
        .await
        .unwrap();
    world.provider.change(|machines| {
        let mut twin = machines[0].clone();
        twin.id = MachineId::parse("m9").unwrap();
        machines.push(twin);
    });
    let group = world
        .compute
        .start(&ask("sweep", 1), &by(), at(0))
        .await
        .unwrap();
    assert_eq!(group.machines[0].id.as_str(), "m1");
    assert_eq!(world.provider.machines(), group.machines);
    let stopped = world
        .audit
        .events()
        .into_iter()
        .find(|event| event.action == Action::Stopped)
        .unwrap();
    assert_eq!(stopped.cause, Cause::Duplicate);
}

#[tokio::test]
async fn spec_compute_003_no_failure_leaves_a_machine_unsaid_and_a_retry_is_whole() {
    let clean = world();
    clean
        .compute
        .start(&ask("sweep", 3), &by(), at(0))
        .await
        .unwrap();
    let calls = clean.provider.calls().len();
    assert_eq!(calls, 5);
    let refused = ComputeError::from(Refusal::NoRoom);
    for first in 0..calls {
        for second in first + 1..calls + 3 {
            for (fault, after) in [
                (Fault::Before(refused.clone()), Fault::AnswerLost),
                (Fault::AnswerLost, Fault::Before(refused.clone())),
                (Fault::AnswerLost, Fault::AnswerLost),
            ] {
                let world = world();
                world.provider.fail(first, fault.clone());
                world.provider.fail(second, after.clone());
                let place = format!("{first} {fault:?}, {second} {after:?}");
                let started = world.compute.start(&ask("sweep", 3), &by(), at(0)).await;
                let error = started.expect_err(&place);
                let said = matches!(error, ComputeError::LeftRunning { .. });
                assert!(said || world.indexes().is_empty(), "{place}: {error}");
                while world.provider.calls().len() <= second {
                    let _ = world.provider.list(None).await;
                }
                let group = world.compute.start(&ask("sweep", 3), &by(), at(0)).await;
                assert_eq!(group.expect(&place).machines.len(), 3);
                assert_eq!(world.indexes(), [0, 1, 2], "{place}");
            }
        }
    }
}

#[tokio::test]
async fn spec_compute_003_a_failed_refill_keeps_the_machines_that_ran() {
    let world = world();
    world
        .compute
        .start(&ask("sweep", 3), &by(), at(0))
        .await
        .unwrap();
    world
        .provider
        .change(|machines| machines.retain(|machine| machine.index == 1));
    let start = world.provider.calls().len() + 3;
    world
        .provider
        .fail(start, Fault::Before(Refusal::NoRoom.into()));
    assert_eq!(
        world.compute.start(&ask("sweep", 3), &by(), at(0)).await,
        Err(Refusal::NoRoom.into())
    );
    assert_eq!(world.indexes(), [1]);
}

struct Slow(Arc<MemoryProvider>);

#[async_trait::async_trait]
impl ComputeProvider for Slow {
    fn cloud(&self) -> nessa_compute::domain::ComputeCloud {
        self.0.cloud()
    }
    fn longest_time(&self) -> Duration {
        self.0.longest_time()
    }
    async fn offers(&self) -> Result<Vec<nessa_compute::domain::Offer>, ComputeError> {
        self.0.offers().await
    }
    async fn list(
        &self,
        group: Option<&GroupName>,
    ) -> Result<Vec<nessa_compute::domain::Machine>, ComputeError> {
        self.0.list(group).await
    }
    async fn start(
        &self,
        spec: &MachineSpec,
    ) -> Result<nessa_compute::domain::Machine, ComputeError> {
        let machine = self.0.start(spec).await?;
        if spec.index == 1 {
            std::future::pending::<()>().await;
        }
        Ok(machine)
    }
    async fn stop(&self, machines: &[MachineId]) -> Result<(), ComputeError> {
        self.0.stop(machines).await
    }
    async fn run(
        &self,
        machine: &nessa_compute::domain::Machine,
        command: &nessa_compute::domain::Command,
    ) -> Result<nessa_compute::domain::CommandEnd, ComputeError> {
        self.0.run(machine, command).await
    }
    async fn private_address(
        &self,
        machine: &nessa_compute::domain::Machine,
    ) -> Result<Option<std::net::IpAddr>, ComputeError> {
        self.0.private_address(machine).await
    }
}

#[tokio::test]
async fn spec_compute_004_a_stop_does_not_wait_for_a_start() {
    let provider = Arc::new(MemoryProvider::new(std::env::temp_dir()));
    let compute = Arc::new(Compute::new(
        Arc::new(Slow(provider.clone())),
        Arc::new(MemoryAudit::default()),
    ));
    let starting = tokio::spawn({
        let compute = compute.clone();
        async move { compute.start(&ask("sweep", 3), &by(), at(0)).await }
    });
    while provider.machines().len() < 2 {
        tokio::task::yield_now().await;
    }
    let name = GroupName::parse("sweep").unwrap();
    tokio::time::timeout(Duration::from_secs(5), compute.stop(&name, &by()))
        .await
        .expect("the stop waited for the start")
        .unwrap();
    assert!(matches!(
        starting.await.unwrap(),
        Err(ComputeError::Uncertain(_))
    ));
    assert!(provider.machines().is_empty());
}

#[tokio::test]
async fn spec_compute_004_a_stop_ends_only_its_group_and_can_be_asked_again() {
    let world = world();
    for name in ["one", "two"] {
        world
            .compute
            .start(&ask(name, 2), &by(), at(0))
            .await
            .unwrap();
    }
    let one = GroupName::parse("one").unwrap();
    assert_eq!(world.compute.stop(&one, &by()).await, Ok(2));
    assert_eq!(world.compute.stop(&one, &by()).await, Ok(0));
    let left = world.compute.groups().await.unwrap();
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].name.as_str(), "two");
    assert_eq!(world.compute.group(&one).await, Ok(None));
}

#[tokio::test]
async fn spec_compute_004_a_group_that_is_stopping_is_not_started_into() {
    let world = world();
    world
        .compute
        .start(&ask("sweep", 1), &by(), at(0))
        .await
        .unwrap();
    world
        .provider
        .change(|machines| machines[0].state = MachineState::Stopping);
    assert!(matches!(
        world.compute.start(&ask("sweep", 1), &by(), at(0)).await,
        Err(ComputeError::Unavailable(_))
    ));
}

#[tokio::test]
async fn spec_compute_005_only_machines_whose_time_is_up_are_ended() {
    let world = world();
    for (name, now) in [("early", 0), ("late", 1)] {
        world
            .compute
            .start(&ask(name, 2), &by(), at(now))
            .await
            .unwrap();
    }
    let system = Initiator("nessa".to_owned());
    let end = |now| world.compute.stop_expired(&system, at(now));
    assert_eq!(end(599).await.unwrap(), []);
    let early = GroupName::parse("early").unwrap();
    assert_eq!(end(600).await.unwrap(), [(early, Ok(2))]);
    assert_eq!(world.indexes(), [0, 1]);
    let last = world.audit.events().pop().unwrap();
    assert_eq!((last.cause, last.by), (Cause::TimeUp, system.clone()));
}

#[tokio::test]
async fn spec_compute_005_one_group_that_cannot_be_ended_does_not_hold_the_others() {
    let world = world();
    for name in ["a", "b"] {
        world
            .compute
            .start(&ask(name, 1), &by(), at(0))
            .await
            .unwrap();
    }
    let stop = world.provider.calls().len() + 1;
    let down = ComputeError::Unavailable("down".to_owned());
    world.provider.fail(stop, Fault::Before(down.clone()));
    let ended = world.compute.stop_expired(&by(), at(600)).await.unwrap();
    assert_eq!(ended[0].1, Err(down));
    assert_eq!(ended[1].1, Ok(1));
    assert_eq!(world.provider.machines().len(), 1);
}

#[tokio::test]
async fn spec_compute_005_a_time_or_shape_that_cannot_be_kept_is_refused_first() {
    let world = world();
    let refused = |change: fn(&mut GroupRequest)| {
        let mut ask = ask("sweep", 1);
        change(&mut ask);
        let world = &world;
        async move {
            world
                .compute
                .start(&ask, &by(), at(0))
                .await
                .expect_err("it started")
        }
    };
    assert_eq!(
        refused(|ask| ask.time = Duration::from_secs(59)).await,
        Refusal::Time.into()
    );
    assert_eq!(
        refused(|ask| ask.time = Duration::from_secs(24 * 60 * 60 + 1)).await,
        Refusal::Time.into()
    );
    assert_eq!(refused(|ask| ask.size = 0).await, Refusal::GroupSize.into());
    assert_eq!(world.provider.calls(), Vec::<&str>::new());
    assert_eq!(
        refused(|ask| ask.shape = "huge".to_owned()).await,
        Refusal::ShapeNotOffered.into()
    );
    assert_eq!(
        refused(|ask| ask.region = Some("there".to_owned())).await,
        Refusal::NoRoom.into()
    );
    assert_eq!(world.count("start"), 0);
}

#[tokio::test]
async fn spec_compute_006_nothing_starts_unrecorded_and_nothing_stays_up_for_a_record() {
    let world = world();
    world.audit.fail(true);
    let unrecorded = |result: Result<(), ComputeError>| {
        assert!(
            matches!(result, Err(ComputeError::AuditFailed { cause: None, .. })),
            "{result:?}"
        );
    };
    let (sweep, by) = (ask("sweep", 2), by());
    let start = || world.compute.start(&sweep, &by, at(0));
    unrecorded(start().await.map(|_| ()));
    assert_eq!(world.count("start"), 0);
    world.audit.fail(false);
    start().await.unwrap();
    world.audit.fail(true);
    let name = GroupName::parse("sweep").unwrap();
    unrecorded(world.compute.stop(&name, &by).await.map(|_| ()));
    assert!(world.provider.machines().is_empty());
    let stop = {
        world.audit.fail(false);
        start().await.unwrap();
        world.audit.fail(true);
        world.provider.calls().len() + 1
    };
    let down = ComputeError::Unavailable("down".to_owned());
    world.provider.fail(stop, Fault::Before(down.clone()));
    let both = world.compute.stop(&name, &by).await;
    assert_eq!(
        both,
        Err(ComputeError::AuditFailed {
            cause: Some(Box::new(down)),
            audit: "the record is full".to_owned()
        })
    );
}
