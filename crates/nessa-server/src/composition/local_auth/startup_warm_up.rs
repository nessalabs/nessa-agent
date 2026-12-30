#[cfg(unix)]
use std::sync::Arc;

#[cfg(unix)]
use crate::agent_warm_up::application::AgentWarmUp;
#[cfg(unix)]
use crate::composition::current_agent::CurrentAgentResolver;

pub(in crate::composition) enum StartupWarmUp {
    #[cfg(unix)]
    Fixed(AgentWarmUp),
    #[cfg(unix)]
    Current(Arc<CurrentAgentResolver>),
}

impl StartupWarmUp {
    #[cfg(unix)]
    pub(in crate::composition) fn start(&self) {
        match self {
            Self::Fixed(warm_up) => warm_up.start(),
            Self::Current(resolver) => resolver.start_warm_up(),
        }
    }

    #[cfg(not(unix))]
    pub(in crate::composition) fn start(&self) {}

    #[cfg(unix)]
    pub(in crate::composition) fn may_hold_resources(&self) -> bool {
        match self {
            Self::Fixed(warm_up) => warm_up.may_hold_resources(),
            Self::Current(resolver) => resolver.warm_up_may_hold_resources(),
        }
    }
}
