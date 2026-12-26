use async_trait::async_trait;
use nessa_contract_sessions::methods::{
    StepAgentsGet, StepAgentsGetError, StepAgentsSet, StepAgentsSetError,
};
use nessa_contract_sessions::shapes::{StepAgents, StepAgentsGetParams, StepAgentsSetParams};
use nessa_conversation::domain::ChannelId;
use nessa_gateway_frame::{Caller, Handle, Reason, Refused};
use nessa_product_values::SharedRefusal;

use super::answers::{answer, pick, step};
use super::{StepAgentArea, StepsFailed};
use crate::door::themselves;

fn invalid<E>() -> Refused<E> {
    Refused::Shared(SharedRefusal::InvalidRequest)
}

fn channel<E>(id: &str) -> Result<ChannelId, Refused<E>> {
    ChannelId::new(id).map_err(|_| invalid())
}

fn refused<E>(
    failed: StepsFailed,
    not_found: E,
    unavailable: fn(Reason<E>) -> Refused<E>,
) -> Refused<E> {
    match failed {
        StepsFailed::ChannelNotFound => Refused::Because(not_found),
        StepsFailed::NotOffered => invalid(),
        StepsFailed::NotConfigured => Refused::Shared(SharedRefusal::Unavailable),
        StepsFailed::Unavailable => unavailable(Reason::Shared(SharedRefusal::Unavailable)),
    }
}

#[async_trait]
impl Handle<StepAgentsGet> for StepAgentArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: StepAgentsGetParams,
    ) -> Result<StepAgents, Refused<StepAgentsGetError>> {
        let by = themselves(caller, caller.frame().to_owned());
        let channel = channel(&params.project_id)?;
        match self.steps.read(by, channel.clone()).await {
            Ok(steps) => Ok(answer(&channel, &steps)),
            Err(failed) => Err(refused(
                failed,
                StepAgentsGetError::ProjectNotFound,
                Refused::nothing_done,
            )),
        }
    }
}

#[async_trait]
impl Handle<StepAgentsSet> for StepAgentArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: StepAgentsSetParams,
    ) -> Result<StepAgents, Refused<StepAgentsSetError>> {
        let by = themselves(caller, params.request_id);
        let channel = channel(&params.project_id)?;
        let steps = params.steps.iter().map(step).collect();
        let chosen = match params.pick {
            Some(asked) => Some(pick(asked).ok_or_else(invalid)?),
            None => None,
        };
        match self.steps.choose(by, channel.clone(), steps, chosen).await {
            Ok(steps) => Ok(answer(&channel, &steps)),
            Err(failed) => Err(refused(
                failed,
                StepAgentsSetError::ProjectNotFound,
                Refused::maybe_done,
            )),
        }
    }
}
