use std::time::Duration;

use async_trait::async_trait;
use base64::{engine::general_purpose::STANDARD, Engine};
use nessa_compute::domain::{Command, JobName, JobState};
use nessa_contract_machines::methods::{
    ComputeGroupsRunScript, ComputeJobsGet, ComputeJobsStart, ComputeJobsStop,
};
use nessa_contract_machines::methods::{
    ComputeGroupsRunScriptError, ComputeJobsGetError, ComputeJobsStartError, ComputeJobsStopError,
};
use nessa_contract_machines::shapes::{
    ComputeJobParams, ComputeJobRead, ComputeJobState, ComputeReadJobParams, ComputeRunParams,
    ComputeRunResult, ComputeStartJobParams,
};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::shapes::EmptyResult;

use crate::compute::application::DeskError;

use super::params::{
    named, place, within, Odd, LONGEST_COMMAND_SCRIPT, LONGEST_JOB_SCRIPT, MOST_INPUT,
};
use super::told::{kept, MOST_STDERR, MOST_STDOUT};
use super::{person, RentedMachinesArea};

#[async_trait]
impl Handle<ComputeGroupsRunScript> for RentedMachinesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ComputeRunParams,
    ) -> Result<ComputeRunResult, Refused<ComputeGroupsRunScriptError>> {
        let place = place(params.cloud, &params.group, params.machine)?;
        let input = STANDARD
            .decode(params.input.unwrap_or_default())
            .map_err(|_| Odd)?;
        if input.len() > MOST_INPUT {
            return Err(Odd.into());
        }
        let script = within(params.script, LONGEST_COMMAND_SCRIPT)?;
        let command = Command::new(&script, input, Duration::from_secs(params.seconds))
            .map_err(DeskError::from)?;
        let end = self.desk.run(&place, &command, &person(caller)).await?;
        let (stdout, out_cut) = kept(&end.stdout, MOST_STDOUT);
        let (stderr, err_cut) = kept(&end.stderr, MOST_STDERR);
        Ok(ComputeRunResult {
            code: end.code.into(),
            stdout,
            stderr,
            cut: out_cut || err_cut,
        })
    }
}

#[async_trait]
impl Handle<ComputeJobsStart> for RentedMachinesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ComputeStartJobParams,
    ) -> Result<EmptyResult, Refused<ComputeJobsStartError>> {
        let place = place(params.cloud, &params.group, params.machine)?;
        let name = named(JobName::parse(&params.job))?;
        let script = within(params.script, LONGEST_JOB_SCRIPT)?;
        self.desk
            .start_job(&place, &name, &script, &person(caller))
            .await?;
        Ok(EmptyResult {})
    }
}

#[async_trait]
impl Handle<ComputeJobsGet> for RentedMachinesArea {
    async fn handle(
        &self,
        _: &Caller,
        params: ComputeReadJobParams,
    ) -> Result<ComputeJobRead, Refused<ComputeJobsGetError>> {
        let place = place(params.cloud, &params.group, params.machine)?;
        let name = named(JobName::parse(&params.job))?;
        let read = self
            .desk
            .read_job(&place, &name, params.from, MOST_STDOUT)
            .await?;
        let (state, code) = match read.state {
            JobState::Running => (ComputeJobState::Running, None),
            JobState::Ended(code) => (ComputeJobState::Ended, Some(code.into())),
            JobState::Stopped => (ComputeJobState::Stopped, None),
            JobState::Lost => (ComputeJobState::Lost, None),
        };
        Ok(ComputeJobRead {
            state,
            code,
            output: STANDARD.encode(&read.output),
            output_bytes: read.output_bytes,
        })
    }
}

#[async_trait]
impl Handle<ComputeJobsStop> for RentedMachinesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ComputeJobParams,
    ) -> Result<EmptyResult, Refused<ComputeJobsStopError>> {
        let place = place(params.cloud, &params.group, params.machine)?;
        let name = named(JobName::parse(&params.job))?;
        self.desk.stop_job(&place, &name, &person(caller)).await?;
        Ok(EmptyResult {})
    }
}
