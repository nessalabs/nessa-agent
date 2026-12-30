mod endpoint;
mod files;
mod standby;
mod wire;

pub use endpoint::{relay_endpoint, Serving};
pub use files::FileIdentity;
pub use standby::{stand_by, StandbyRelay};

use std::time::Duration;

#[derive(Clone, Copy, Debug)]
pub struct RelayTiming {
    pub handshake: Duration,
    pub route_wait: Duration,
    pub route_poll: Duration,
}

impl RelayTiming {
    pub fn for_lease(ttl: Duration) -> Self {
        Self {
            handshake: Duration::from_secs(10),
            route_wait: ttl,
            route_poll: (ttl / 20).max(Duration::from_millis(20)),
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/leader_relay/relay.rs"]
mod tests;
