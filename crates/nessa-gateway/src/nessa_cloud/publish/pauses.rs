use std::time::Duration;

use async_trait::async_trait;
use nessa_publish::application::Pauses;

pub struct TimerPauses;

#[async_trait]
impl Pauses for TimerPauses {
    async fn pause(&self, time: Duration) {
        nessa_timer::clock::sleep(time).await;
    }
}
