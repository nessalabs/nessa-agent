use super::state::GuestRoutes;
use crate::conversation::application::ConversationService;
use crate::timer::clock;
use nessa_auth::application::ports::Clock;
use std::{sync::Arc, time::Duration};

const SETTLE_AT_MOST: Duration = Duration::from_secs(60);

pub fn follow_guests(
    guests: &Arc<GuestRoutes>,
    service: ConversationService,
    wall: Arc<dyn Clock>,
) {
    let roster = Arc::downgrade(&guests.roster);
    let mut changes = guests.roster.changes();
    tokio::spawn(async move {
        loop {
            let Some(held) = roster.upgrade() else {
                return;
            };
            let wait = held
                .earliest_until_ms()
                .map(|until| {
                    Duration::from_millis(
                        until
                            .saturating_sub(wall.unix_milliseconds())
                            .saturating_add(1),
                    )
                })
                .map_or(SETTLE_AT_MOST, |wait| wait.min(SETTLE_AT_MOST));
            drop(held);
            service.wake_shared_turns();
            tokio::select! {
                changed = changes.changed() => if changed.is_err() { return },
                () = clock::sleep(wait) => {}
            }
        }
    });
}
