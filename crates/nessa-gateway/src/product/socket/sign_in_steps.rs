use crate::timer::clock;
use nessa_timer::clock::Instant;
use std::time::Duration;

const SLOW_SIGN_IN: Duration = Duration::from_secs(1);

#[derive(Clone, Copy)]
pub(super) enum SignInStep {
    Client,
    Credential,
    Record,
    Standing,
}

pub(super) struct SignInSteps {
    step: SignInStep,
    since: Instant,
    took: [Duration; 4],
    signed_in: bool,
}

impl SignInSteps {
    pub(super) fn start() -> Self {
        Self {
            step: SignInStep::Client,
            since: clock::now(),
            took: [Duration::ZERO; 4],
            signed_in: false,
        }
    }

    pub(super) fn reach(&mut self, step: SignInStep) {
        let now = clock::now();
        self.took[self.step as usize] += now.saturating_duration_since(self.since);
        self.step = step;
        self.since = now;
    }

    pub(super) fn finish(&mut self) {
        self.signed_in = true;
    }
}

impl Drop for SignInSteps {
    fn drop(&mut self) {
        self.reach(self.step);
        let [client, credential, record, standing] = self.took;
        if credential + record + standing < SLOW_SIGN_IN {
            return;
        }
        tracing::warn!(
            target: "nessa_gateway::sign_in",
            signed_in = self.signed_in,
            client_ms = client.as_millis() as u64,
            credential_ms = credential.as_millis() as u64,
            record_ms = record.as_millis() as u64,
            standing_ms = standing.as_millis() as u64,
            "signing in was slow"
        );
    }
}
