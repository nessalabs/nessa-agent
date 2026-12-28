use crate::agents::domain::value_objects::HostAnswer;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Readiness {
    Ready,
    NeedsAuthentication,
    NotInstalled,
    NotConfigured,
    AuthenticationUnknown,
    Unverified,
}

impl Readiness {
    pub fn from_host(answers: Option<(HostAnswer, Option<HostAnswer>)>) -> Self {
        let Some((installed, authenticated)) = answers else {
            return Readiness::NotConfigured;
        };
        match (installed, authenticated) {
            (HostAnswer::Unusable, _) => Readiness::Unverified,
            (HostAnswer::No | HostAnswer::Undetermined, _) => Readiness::NotInstalled,
            (HostAnswer::Yes, None) => Readiness::Ready,
            (HostAnswer::Yes, Some(HostAnswer::Yes)) => Readiness::Ready,
            (HostAnswer::Yes, Some(HostAnswer::No)) => Readiness::NeedsAuthentication,
            (HostAnswer::Yes, Some(HostAnswer::Undetermined | HostAnswer::Unusable)) => {
                Readiness::AuthenticationUnknown
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/agents/domain.rs"]
mod tests;
