use async_trait::async_trait;
use nessa_alarms::WallAlarms;
use nessa_view_timers::application::{Alarms, TimerId};

pub struct GatewayAlarms(WallAlarms<TimerId>);

impl GatewayAlarms {
    pub fn on_the_wall_clock() -> Self {
        Self(WallAlarms::on_the_wall_clock())
    }
}

#[async_trait]
impl Alarms for GatewayAlarms {
    fn now(&self) -> u64 {
        self.0.now()
    }

    fn set(&self, id: &TimerId, at: Option<u64>) {
        self.0.set(id, at);
    }

    async fn due(&self) -> TimerId {
        self.0.due().await
    }
}
