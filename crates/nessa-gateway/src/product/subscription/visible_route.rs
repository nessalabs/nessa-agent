//! Derives live-route demand from the existing view and window owners.
//! A warm subscription outlives pane focus. Window publication releases the
//! lease even while the view awaits a socket write.
use crate::conversation::application::WindowFocus;
use nessa_peer_gateways::infrastructure::PeerLiveRecordSelection;
use nessa_protocol::conversation::domain::ConversationId;
use tokio::sync::watch;

pub(super) async fn follow_visible_route<Lease: Send + 'static>(
    conversation: ConversationId,
    focus: WindowFocus,
    mut routes: watch::Receiver<Option<PeerLiveRecordSelection>>,
    mut slot: watch::Receiver<u64>,
    hold: impl Fn(PeerLiveRecordSelection) -> Option<Lease>,
) {
    let mut held_route = None;
    let mut view = None;
    loop {
        let focused = focus.current();
        let route = routes.borrow_and_update().clone();
        let wanted = focused
            .as_ref()
            .filter(|state| state.conversation() == &conversation)
            .cloned()
            .zip(route);
        if held_route != wanted {
            view = None;
            held_route = wanted;
        }
        if view.is_none() {
            view = held_route
                .as_ref()
                .and_then(|(state, selection)| focus.hold(state, || hold(selection.clone())));
        }

        let changed: Result<(), watch::error::RecvError> = tokio::select! {
            result = routes.changed() => result,
            result = slot.changed() => result,
            () = focus.changed(&focused) => Ok(()),
        };
        if changed.is_err() {
            return;
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/product/socket/subscriptions/visible_route.rs"]
mod tests;
