use std::{ffi::OsString, path::PathBuf, sync::Arc, time::Duration};

use async_trait::async_trait;
use nessa_agent_ports::agent_execution::search_path::LaunchSearchPath;
use nessa_services::{
    application::{Ending, Keeper, Kept, KeptFailure},
    domain::{Service, ServiceId},
};
use shepherd::{
    EnvPolicy, GracePeriod, KeptError, KeptName, KeptProcess, KeptProcesses, KeptSpec, ProcessSpec,
    TerminateOptions,
};

use crate::LogFiles;

const OWNER: &str = "nessa-gateway";
const ASKED_FIRST: Duration = Duration::from_secs(5);
const FORCED_WITHIN: Duration = Duration::from_secs(5);

pub struct ShepherdKeeper {
    kept: KeptProcesses,
    logs: LogFiles,
    environment: Vec<(OsString, OsString)>,
    search_path: Arc<dyn LaunchSearchPath>,
}

impl ShepherdKeeper {
    pub fn new(
        records: PathBuf,
        logs: LogFiles,
        environment: Vec<(OsString, OsString)>,
        search_path: Arc<dyn LaunchSearchPath>,
    ) -> Result<Self, KeptFailure> {
        Ok(Self {
            kept: shepherd::kept_processes(records, OWNER).map_err(failure)?,
            logs,
            environment,
            search_path,
        })
    }

    async fn environment(&self) -> Vec<(OsString, OsString)> {
        let mut environment = self.environment.clone();
        if environment.iter().all(|(name, _)| name != "PATH") {
            let path = self.search_path.search_path().await;
            environment.extend(path.map(|path| ("PATH".into(), path)));
        }
        environment
    }
}

fn failure(error: KeptError) -> KeptFailure {
    match error {
        KeptError::Unsupported => KeptFailure::Unsupported,
        KeptError::Busy(_) => KeptFailure::Busy,
        other => KeptFailure::Failed(other.to_string()),
    }
}

fn kept_name(service: &ServiceId) -> Result<KeptName, KeptFailure> {
    KeptName::new(service.as_str()).map_err(|error| KeptFailure::Failed(error.to_string()))
}

struct OneProgram {
    kept: KeptProcesses,
    name: KeptName,
    process: Option<KeptProcess>,
}

#[async_trait]
impl Kept for OneProgram {
    fn session(&self) -> Option<u32> {
        self.process.as_ref().map(KeptProcess::os_pid)
    }

    async fn exited(&mut self) -> bool {
        match &self.process {
            Some(process) => process.exited().await.stragglers,
            None => std::future::pending().await,
        }
    }

    async fn end(&mut self) -> Ending {
        if self.process.is_none() {
            match self.kept.adopt(&self.name).await {
                Ok(Some(process)) => self.process = Some(process),
                Ok(None) => return Ending::Gone { left_over: true },
                Err(error) => {
                    tracing::warn!(%error, name = %self.name, "a service could not be reached");
                    return Ending::StillRuns;
                }
            }
        }
        let Some(process) = self.process.take() else {
            return Ending::StillRuns;
        };
        let ended = process
            .terminate(TerminateOptions {
                grace: GracePeriod::new(ASKED_FIRST),
                force_timeout: Some(FORCED_WITHIN),
            })
            .await;
        if ended.exit.is_some() {
            return Ending::Gone {
                left_over: !ended.outcome.is_verified(),
            };
        }
        self.process = self.kept.adopt(&self.name).await.ok().flatten();
        Ending::StillRuns
    }
}

#[async_trait]
impl Keeper for ShepherdKeeper {
    fn can_keep(&self) -> bool {
        cfg!(unix)
    }

    async fn start(&self, service: &Service) -> Result<Box<dyn Kept>, KeptFailure> {
        let name = kept_name(&service.id)?;
        let (logs, id, run) = (self.logs.clone(), service.id.clone(), service.run.number());
        let log = logs.file(&id, run);
        nessa_telemetry::blocking(move || logs.make_room(&id, run))
            .await
            .map_err(|error| KeptFailure::Failed(error.to_string()))?
            .map_err(|error| KeptFailure::Failed(error.to_string()))?;
        let spec = ProcessSpec::new("/bin/bash")
            .arg("--noprofile")
            .arg("--norc")
            .arg("-c")
            .arg(service.command.text())
            .cwd(&service.folder)
            .env(EnvPolicy::Clear(self.environment().await));
        let started = self
            .kept
            .start(KeptSpec::new(name.clone(), spec).log(log))
            .await
            .map_err(failure)?;
        Ok(Box::new(OneProgram {
            kept: self.kept.clone(),
            name,
            process: Some(started),
        }))
    }

    async fn take_back(&self, service: &ServiceId) -> Result<Option<Box<dyn Kept>>, KeptFailure> {
        let name = kept_name(service)?;
        let found = self.kept.adopt(&name).await.map_err(failure)?;
        Ok(found.map(|process| {
            Box::new(OneProgram {
                kept: self.kept.clone(),
                name,
                process: Some(process),
            }) as Box<dyn Kept>
        }))
    }
}
