use super::ByAccount;
use async_trait::async_trait;
use nessa_cloud_client::{CallProblem, CloudRequest, Method, SignedCalls, Target};
use nessa_cloud_contract::{
    PhoneAlertAnswer, PhoneAlertEnvironment, PhoneAlertKind, PhoneAlertOutcome,
    SendPhoneAlertRequest, SEND_PHONE_ALERT,
};
use nessa_device_pairing::alerts::application::{AlertKind, PushService};
use nessa_gateway_machines::phone_alerts::{PhoneAlert, SendsAlerts, Sent};
use std::time::Duration;

const MOST_ANSWER_BYTES: usize = 4096;
const TRIES_AGAIN_AFTER: Duration = Duration::from_secs(30);

pub(super) struct ThroughCloud {
    pub(super) account: ByAccount,
    pub(super) computer: String,
}

fn asked(alert: PhoneAlert, computer: String) -> SendPhoneAlertRequest {
    SendPhoneAlertRequest {
        token: alert.token.expose().to_owned(),
        environment: match alert.service {
            PushService::Development => PhoneAlertEnvironment::Development,
            PushService::Production => PhoneAlertEnvironment::Production,
        },
        kind: match alert.kind {
            AlertKind::NeedsYou => PhoneAlertKind::NeedsYou,
            AlertKind::Finished => PhoneAlertKind::Finished,
            AlertKind::Failed => PhoneAlertKind::Failed,
            AlertKind::Handoff => PhoneAlertKind::Handoff,
        },
        computer,
        chat: alert.chat,
        thing: alert.thing,
    }
}

fn told(answer: &[u8]) -> Sent {
    match serde_json::from_slice::<PhoneAlertAnswer>(answer) {
        Ok(answer) if answer.outcome == PhoneAlertOutcome::PhoneGone => Sent::PhoneGone,
        Ok(_) => Sent::Done,
        Err(_) => {
            tracing::warn!("what Nessa Cloud said of an alert can't be read");
            Sent::Done
        }
    }
}

fn refused(problem: CallProblem) -> Sent {
    match problem {
        CallProblem::SlowDown { retry_after } => Sent::Later(retry_after.max(TRIES_AGAIN_AFTER)),
        CallProblem::NotReached | CallProblem::NoAnswer | CallProblem::Unavailable => {
            Sent::Later(TRIES_AGAIN_AFTER)
        }
        problem => {
            tracing::warn!(?problem, "an alert was not sent");
            Sent::Done
        }
    }
}

#[async_trait]
impl SendsAlerts for ThroughCloud {
    async fn send(&self, alert: PhoneAlert) -> Sent {
        let holding = match self.account.signed_in.pass().await {
            Ok(Some(pass)) => pass.holds().ok(),
            Ok(None) => None,
            Err(_) => return Sent::Later(TRIES_AGAIN_AFTER),
        };
        let Some(holding) = holding else {
            return Sent::Done;
        };
        let body = asked(alert, self.computer.clone());
        let request = Target::of_route(SEND_PHONE_ALERT, &[], &[])
            .and_then(|target| CloudRequest::json(Method::Post, target, &body));
        let request = match request {
            Ok(request) => request.answered_by_at_most(MOST_ANSWER_BYTES),
            Err(_) => return refused(CallProblem::CannotBeSent),
        };
        let calls = self.account.calls.with(holding.pass().clone());
        match calls.send(&request).await {
            Ok(answer) => told(&answer),
            Err(error) => refused(error.into_problem()),
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/composition/phone_alerts_cloud.rs"]
mod tests;
