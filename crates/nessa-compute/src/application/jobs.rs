use std::time::Duration;

use super::Compute;
use crate::domain::{
    Command, CommandEnd, ComputeError, Job, JobName, JobRead, JobState, Machine, Refusal,
    MOST_OUTPUT_BYTES,
};

const START: &str = include_str!("jobs/start.sh");
const READ: &str = include_str!("jobs/read.sh");
const STOP: &str = include_str!("jobs/stop.sh");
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
    ) -> Result<Job, ComputeError> {
        let command = Command::new(&script(START, name, ""), text.as_bytes().to_vec(), JOB_CALL)?;
        let end = self.provider.run(machine, &command).await?;
        match first_line(&end)?.0 {
            "started" => Ok(Job {
                machine: machine.clone(),
                name: name.clone(),
            }),
            "differs" => Err(Refusal::JobDiffers.into()),
            line => Err(unknown(line)),
        }
    }

    pub async fn read_job(&self, job: &Job, from: u64) -> Result<JobRead, ComputeError> {
        let bounds = format!("from={}\nmost={MOST_READ}\n", from.saturating_add(1));
        let command = Command::new(&script(READ, &job.name, &bounds), Vec::new(), JOB_CALL)?;
        read_answer(&self.provider.run(&job.machine, &command).await?)
    }

    pub async fn stop_job(&self, job: &Job) -> Result<(), ComputeError> {
        let command = Command::new(&script(STOP, &job.name, ""), Vec::new(), JOB_CALL)?;
        let end = self.provider.run(&job.machine, &command).await?;
        match first_line(&end)?.0 {
            "stopped" => Ok(()),
            "none" => Err(ComputeError::NotFound),
            line => Err(unknown(line)),
        }
    }
}
