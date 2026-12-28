use std::sync::Arc;

use nessa_account_key::application::Clock;

pub struct KeyClock(pub Arc<dyn nessa_auth_ports::application::ports::Clock>);

impl Clock for KeyClock {
    fn now_ms(&self) -> u64 {
        self.0.unix_milliseconds()
    }
}
