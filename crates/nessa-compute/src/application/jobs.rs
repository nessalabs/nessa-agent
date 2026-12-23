use std::time::Duration;

use super::{
    compute::{done_unrecorded, settled},
    Action, Compute, Initiator,
};
use crate::domain::{
    Command, CommandEnd, ComputeError, Job, JobName, JobRead, JobState, Machine, Refusal,
    MOST_OUTPUT_BYTES,
};

const START: &str = include_str!("jobs/start.sh");
const READ: &str = concat!(include_str!("jobs/alive.sh"), include_str!("jobs/read.sh"));
const STOP: &str = concat!(include_str!("jobs/alive.sh"), include_str!("jobs/stop.sh"));
const JOB_CALL: Duration = Duration::from_secs(60);
const MOST_READ: usize = MOST_OUTPUT_BYTES - 1024;

fn script(text: &str, name: &JobName, more: &str) -> String {
    format!("job={}\n{more}{text}", name.as_str())
}

fn first_line(end: &CommandEnd) -> Result<(&str, &[u8]), ComputeError> {
    let unreadable = || {
        ComputeError::Uncertain(format!(
            "the machine answered the job call with exit code {}",
            end.code
        ))
    };
    if end.code != 0 {
        return Err(unreadable());
    }
    let bytes = &end.stdout.bytes;
    let at = bytes
        .iter()
        .position(|byte| *byte == b'\n')
        .ok_or_else(unreadable)?;
    let line = std::str::from_utf8(&bytes[..at]).map_err(|_| unreadable())?;
    Ok((line, &bytes[at + 1..]))
}

fn unknown(line: &str) -> ComputeError {
    let line: String = line.chars().take(100).collect();
    ComputeError::Uncertain(format!("the machine answered the job call with {line:?}"))
}

fn read_answer(end: &CommandEnd) -> Result<JobRead, ComputeError> {
    let (line, output) = first_line(end)?;
    let mut words = line.split(' ');
    let state = match words.next() {
        Some("none") => return Err(ComputeError::NotFound),
        Some("running") => JobState::Running,
        Some("stopped") => JobState::Stopped,
        Some("lost") => JobState::Lost,
        Some("ended") => JobState::Ended(
            words
                .next()
                .and_then(|code| code.parse().ok())
                .ok_or_else(|| unknown(line))?,
        ),
        _ => return Err(unknown(line)),
    };
    let output_bytes = words
        .next()
        .and_then(|size| size.parse().ok())
        .ok_or_else(|| unknown(line))?;
    Ok(JobRead {
        state,
        output: output.to_vec(),
        output_bytes,
    })
}

impl Compute {
    pub async fn start_job(
        &self,
        machine: &Machine,
        name: &JobName,
        text: &str,
        by: &Initiator,
    ) -> Result<Job, ComputeError> {
        let size = format!("size={}\n", text.len());
        let command = Command::new(
            &script(START, name, &size),
            text.as_bytes().to_vec(),
            JOB_CALL,
        )?;
        self.record_on(machine, by, Action::JobStartAsked(name.clone()))
            .await?;
        let started = match self.answer(machine, &command).await.as_deref() {
            Ok("started") => Ok(Job {
                machine: machine.clone(),
                name: name.clone(),
            }),
            Ok("differs") => Err(Refusal::JobDiffers.into()),
            Ok("cut") => Err(ComputeError::Unavailable(
                "the job's script did not arrive whole".to_owned(),
            )),
            Ok(line) => Err(unknown(line)),
            Err(error) => Err(error.clone()),
        };
        let action = match &started {
            Ok(_) => Action::JobStarted(name.clone()),
            Err(error) => Action::JobStartFailed(name.clone(), error.clone()),
        };
        let recorded = self
            .record_on(machine, by, action)
            .await
            .map_err(|error| done_unrecorded(error, "the job was started"));
        settled(started, recorded)
    }

    pub async fn read_job(
        &self,
        job: &Job,
        from: u64,
        most: usize,
    ) -> Result<JobRead, ComputeError> {
        let most = most.min(MOST_READ);
        let bounds = format!("from={}\nmost={most}\n", from.saturating_add(1));
        let command = Command::new(&script(READ, &job.name, &bounds), Vec::new(), JOB_CALL)?;
        read_answer(&self.provider.run(&job.machine, &command).await?)
    }

    pub async fn stop_job(&self, job: &Job, by: &Initiator) -> Result<(), ComputeError> {
        let command = Command::new(&script(STOP, &job.name, ""), Vec::new(), JOB_CALL)?;
        let stopped = match self.answer(&job.machine, &command).await.as_deref() {
            Ok("stopped") => Ok(()),
            Ok("none") => Err(ComputeError::NotFound),
            Ok(line) => Err(unknown(line)),
            Err(error) => Err(error.clone()),
        };
        let action = match &stopped {
            Ok(()) => Action::JobStopped(job.name.clone()),
            Err(error) => Action::JobStopFailed(job.name.clone(), error.clone()),
        };
        settled(stopped, self.record_on(&job.machine, by, action).await)
    }

    async fn answer(&self, machine: &Machine, command: &Command) -> Result<String, ComputeError> {
        let end = self.provider.run(machine, command).await?;
        first_line(&end).map(|(line, _)| line.to_owned())
    }
}
