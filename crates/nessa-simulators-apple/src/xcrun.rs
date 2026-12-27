#![allow(clippy::disallowed_types)]

use std::{collections::BTreeMap, io, path::PathBuf, process::Stdio, time::Duration};

use async_trait::async_trait;
use nessa_timer::clock;
use serde::Deserialize;
use tokio::process::Command;

use nessa_simulators::{
    application::{Apple, SimulatorError},
    domain::{Mac, Missing, Power, Simulator, SimulatorId, System},
};

use crate::ProgramEnv;

const READ_TIME: Duration = Duration::from_secs(30);
pub const POWER_TIME: Duration = Duration::from_secs(180);
const IOS: &str = "com.apple.CoreSimulator.SimRuntime.iOS-";
const NO_SUCH_TOOL: i32 = 72;
const MOST_WORDS: usize = 600;

pub struct Xcrun {
    pub program: Option<PathBuf>,
    pub env: ProgramEnv,
    pub power_time: Duration,
}

#[derive(Deserialize)]
struct Devices {
    devices: BTreeMap<String, Vec<Device>>,
}

#[derive(Deserialize)]
struct Device {
    udid: String,
    name: String,
    state: String,
    #[serde(rename = "isAvailable", default)]
    is_available: bool,
}

struct Ended {
    code: Option<i32>,
    stdout: Vec<u8>,
    words: String,
}

impl Device {
    fn simulator(self, system: &System) -> Option<Simulator> {
        let power = match self.state.as_str() {
            "Booted" => Power::On,
            "Booting" => Power::Starting,
            "Shutting Down" => Power::Stopping,
            _ => Power::Off,
        };
        self.is_available.then_some(())?;
        Some(Simulator {
            id: SimulatorId::parse(&self.udid)?,
            name: self.name,
            system: system.clone(),
            power,
        })
    }
}

impl Xcrun {
    async fn run(&self, args: &[&str], time: Duration) -> Result<Ended, SimulatorError> {
        let Some(program) = &self.program else {
            return Err(SimulatorError::NotReady(Missing::Mac));
        };
        let child = Command::new(program)
            .arg("simctl")
            .args(args)
            .env_clear()
            .envs((self.env)())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn();
        let child = match child {
            Ok(child) => child,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Err(SimulatorError::NotReady(Missing::Xcode));
            }
            Err(error) => return Err(SimulatorError::failed(error.to_string())),
        };
        match clock::timeout(time, child.wait_with_output()).await {
            Ok(Ok(output)) => Ok(Ended {
                code: output.status.code(),
                stdout: output.stdout,
                words: String::from_utf8_lossy(&output.stderr)
                    .trim()
                    .chars()
                    .take(MOST_WORDS)
                    .collect(),
            }),
            Ok(Err(error)) => Err(SimulatorError::failed(error.to_string())),
            Err(_) => Err(SimulatorError::perhaps(
                "Apple's Simulator did not answer in time",
            )),
        }
    }
}

impl Xcrun {
    async fn settled(
        &self,
        id: &SimulatorId,
        wanted: Power,
        why: SimulatorError,
    ) -> Result<(), SimulatorError> {
        let SimulatorError::Failed {
            words,
            perhaps_done,
        } = why
        else {
            return Err(why);
        };
        match self.read().await.map(|mac| mac.power(id)) {
            Ok(Some(power)) if power == wanted => Ok(()),
            Ok(Some(Power::On | Power::Off)) if !perhaps_done => Err(SimulatorError::failed(words)),
            _ => Err(SimulatorError::perhaps(words)),
        }
    }
}

#[async_trait]
impl Apple for Xcrun {
    async fn read(&self) -> Result<Mac, SimulatorError> {
        let ended = match self.run(&["list", "devices", "-j"], READ_TIME).await {
            Ok(ended) => ended,
            Err(SimulatorError::NotReady(missing)) => return Ok(Mac::lacking(missing)),
            Err(SimulatorError::Failed { words, .. }) => return Err(SimulatorError::failed(words)),
            Err(error) => return Err(error),
        };
        match ended.code {
            Some(0) => {}
            Some(NO_SUCH_TOOL) => return Ok(Mac::lacking(Missing::Xcode)),
            _ => return Err(SimulatorError::failed(ended.words)),
        }
        let read: Devices = serde_json::from_slice(&ended.stdout)
            .map_err(|error| SimulatorError::failed(error.to_string()))?;
        let simulators: Vec<Simulator> = read
            .devices
            .into_iter()
            .filter_map(|(runtime, devices)| {
                let system = System::ios(runtime.strip_prefix(IOS)?)?;
                Some(
                    devices
                        .into_iter()
                        .filter_map(move |device| device.simulator(&system)),
                )
            })
            .flatten()
            .collect();
        Ok(Mac {
            missing: simulators.is_empty().then_some(Missing::System),
            simulators,
        })
    }

    async fn turn_on(&self, id: &SimulatorId) -> Result<(), SimulatorError> {
        let until = clock::now() + self.power_time;
        let boot = self.run(&["boot", id.as_str()], self.power_time).await;
        let boot = match boot {
            Ok(ended) => ended,
            Err(error) => return self.settled(id, Power::On, error).await,
        };
        let left = until.saturating_duration_since(clock::now());
        let ready = match self.run(&["bootstatus", id.as_str()], left).await {
            Ok(ended) if ended.code == Some(0) => return Ok(()),
            Ok(ended) => SimulatorError::failed(ended.words),
            Err(error) => error,
        };
        let why = if boot.code == Some(0) {
            ready
        } else {
            SimulatorError::failed(boot.words)
        };
        self.settled(id, Power::On, why).await
    }

    async fn turn_off(&self, id: &SimulatorId) -> Result<(), SimulatorError> {
        let why = match self.run(&["shutdown", id.as_str()], self.power_time).await {
            Ok(ended) if ended.code == Some(0) => return Ok(()),
            Ok(ended) => SimulatorError::failed(ended.words),
            Err(error) => error,
        };
        self.settled(id, Power::Off, why).await
    }
}
