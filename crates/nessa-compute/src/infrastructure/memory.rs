use std::{
    collections::HashMap,
    net::{IpAddr, Ipv4Addr},
    path::PathBuf,
    sync::{Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use async_trait::async_trait;
use zeroize::Zeroizing;

use crate::{
    application::{ComputeAudit, ComputeEvent, ComputeProvider},
    domain::{
        Command, CommandEnd, ComputeCloud, ComputeError, GroupName, Machine, MachineId,
        MachineSpec, MachineState, Offer, Regions, MOST_OUTPUT_BYTES,
    },
    infrastructure::{Program, Programs, SystemPrograms},
};

pub const SHAPE: &str = "small";
pub const REGION: &str = "here";

#[derive(Clone, Debug)]
pub enum Fault {
    Before(ComputeError),
    AnswerLost,
}

#[derive(Default)]
struct Held {
    machines: Vec<Machine>,
    made: usize,
    calls: Vec<&'static str>,
    faults: HashMap<usize, Fault>,
    input_left: Option<usize>,
}

pub struct MemoryProvider {
    homes: PathBuf,
    held: Mutex<Held>,
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn lost() -> ComputeError {
    ComputeError::Uncertain("the answer was lost".to_owned())
}

impl MemoryProvider {
    pub fn new(homes: PathBuf) -> Self {
        Self {
            homes,
            held: Mutex::default(),
        }
    }

    pub fn fail(&self, call: usize, fault: Fault) {
        locked(&self.held).faults.insert(call, fault);
    }

    pub fn cut_next_input(&self, left: usize) {
        locked(&self.held).input_left = Some(left);
    }

    pub fn calls(&self) -> Vec<&'static str> {
        locked(&self.held).calls.clone()
    }

    pub fn machines(&self) -> Vec<Machine> {
        locked(&self.held).machines.clone()
    }

    pub fn change(&self, change: impl FnOnce(&mut Vec<Machine>)) {
        change(&mut locked(&self.held).machines);
    }

    fn call(&self, name: &'static str) -> Result<bool, ComputeError> {
        let mut held = locked(&self.held);
        let at = held.calls.len();
        held.calls.push(name);
        match held.faults.remove(&at) {
            Some(Fault::Before(error)) => Err(error),
            Some(Fault::AnswerLost) => Ok(true),
            None => Ok(false),
        }
    }
}

#[async_trait]
impl ComputeProvider for MemoryProvider {
    fn cloud(&self) -> ComputeCloud {
        ComputeCloud::Lambda
    }

    fn longest_time(&self) -> Duration {
        Duration::from_secs(24 * 60 * 60)
    }

    async fn offers(&self) -> Result<Vec<Offer>, ComputeError> {
        if self.call("offers")? {
            return Err(lost());
        }
        Ok(vec![Offer {
            shape: SHAPE.to_owned(),
            gpu: Some("T4".to_owned()),
            gpus: 1,
            cents_per_hour: Some(50),
            regions: Regions::WithRoom(vec![REGION.to_owned()]),
        }])
    }

    async fn list(&self, group: Option<&GroupName>) -> Result<Vec<Machine>, ComputeError> {
        if self.call("list")? {
            return Err(lost());
        }
        Ok(self
            .machines()
            .into_iter()
            .filter(|machine| group.is_none_or(|group| machine.group == *group))
            .collect())
    }

    async fn start(&self, spec: &MachineSpec) -> Result<Machine, ComputeError> {
        let answer_lost = self.call("start")?;
        let mut held = locked(&self.held);
        held.made += 1;
        let machine = Machine {
            id: MachineId::parse(&format!("m{}", held.made)).map_err(|_| ComputeError::NotFound)?,
            group: spec.group.clone(),
            index: spec.index,
            shape: spec.shape.clone(),
            region: spec.region.clone(),
            ask: spec.ask.clone(),
            state: MachineState::Ready,
            until: spec.until,
        };
        held.machines.push(machine.clone());
        if answer_lost {
            return Err(lost());
        }
        Ok(machine)
    }

    async fn stop(&self, machines: &[MachineId]) -> Result<(), ComputeError> {
        let answer_lost = self.call("stop")?;
        self.change(|held| held.retain(|machine| !machines.contains(&machine.id)));
        if answer_lost {
            return Err(lost());
        }
        Ok(())
    }

    async fn run(&self, machine: &Machine, command: &Command) -> Result<CommandEnd, ComputeError> {
        let home = self.homes.join(machine.id.as_str());
        std::fs::create_dir_all(&home)
            .map_err(|error| ComputeError::Unavailable(error.to_string()))?;
        let input = command.input();
        let left = locked(&self.held).input_left.take().unwrap_or(input.len());
        let ended = SystemPrograms
            .run(Program {
                path: "/bin/sh".into(),
                args: vec!["-c".into(), command.script().into()],
                env: vec![
                    ("HOME".into(), home.into()),
                    ("PATH".into(), "/usr/local/bin:/usr/bin:/bin".into()),
                ],
                input: Zeroizing::new(input[..left].to_vec()),
                time: command.time(),
                keep: MOST_OUTPUT_BYTES,
            })
            .await
            .map_err(|error| ComputeError::Uncertain(format!("{error:?}")))?;
        Ok(CommandEnd {
            code: ended.code.ok_or_else(lost)?,
            stdout: ended.stdout,
            stderr: ended.stderr,
        })
    }

    async fn private_address(&self, machine: &Machine) -> Result<Option<IpAddr>, ComputeError> {
        let last = u8::try_from(machine.index).unwrap_or(u8::MAX);
        Ok(Some(Ipv4Addr::new(10, 0, 0, last).into()))
    }
}

#[derive(Default)]
pub struct MemoryAudit {
    events: Mutex<Vec<ComputeEvent>>,
    fails_from: Mutex<Option<usize>>,
}

impl MemoryAudit {
    pub fn events(&self) -> Vec<ComputeEvent> {
        locked(&self.events).clone()
    }

    pub fn fail(&self, failing: bool) {
        *locked(&self.fails_from) = failing.then_some(0);
    }

    pub fn fail_after(&self, more: usize) {
        *locked(&self.fails_from) = Some(self.events().len() + more);
    }
}

#[async_trait]
impl ComputeAudit for MemoryAudit {
    async fn record(&self, event: ComputeEvent) -> Result<(), String> {
        let mut events = locked(&self.events);
        if locked(&self.fails_from).is_some_and(|from| events.len() >= from) {
            return Err("the record is full".to_owned());
        }
        events.push(event);
        Ok(())
    }
}
