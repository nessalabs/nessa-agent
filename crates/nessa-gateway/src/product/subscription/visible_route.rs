//! Derives live-route demand from the existing view and window owners.
use crate::conversation::application::WindowFocus;
use nessa_peer_gateways::infrastructure::PeerLiveRecordSelection;
use nessa_protocol::conversation::domain::ConversationId;
use tokio::sync::watch;

// A warm subscription can outlive what the window draws, and a blocked view
// send must not hold a lease for an already closed pane.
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
