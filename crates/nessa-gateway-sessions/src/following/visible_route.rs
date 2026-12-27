//! Derives live-route demand from the existing view and window owners.
//! A follow outlives pane focus. Window publication releases the
//! lease even while the view awaits a socket write.
use nessa_conversation::application::WindowFocus;
use nessa_session_view::domain::ConversationId;
use tokio::sync::watch;

pub(super) async fn follow_visible_route<Route, Lease>(
    conversation: ConversationId,
    focus: WindowFocus,
    mut routes: watch::Receiver<Option<Route>>,
    mut slot: watch::Receiver<u64>,
    hold: impl Fn(Route) -> Option<Lease>,
) where
    Route: Clone + PartialEq + Send + Sync + 'static,
    Lease: Send + 'static,
{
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
mod tests {
    use super::*;
    use nessa_auth::domain::{OrganizationId, PrincipalId};
    use nessa_conversation::application::WorkspaceWindows;
    use nessa_workspace_windows::{
        PaneContent, WindowArrangement, WindowColumn, WindowPane, WindowPanel, WindowShowing,
        WorkspaceWindow,
    };
    use std::{
        sync::{Arc, Mutex},
        time::Duration,
    };
    use tokio::{sync::mpsc, task::JoinHandle, time::timeout};

    #[derive(Clone, Debug, PartialEq, Eq)]
    struct Route {
        conversation: ConversationId,
        peer: u8,
    }

    #[derive(Clone, Debug, PartialEq, Eq)]
    enum Event {
        Held(Route),
        Released(Route),
    }

    struct Slot {
        held: Mutex<Option<(Route, usize)>>,
        changed: watch::Sender<u64>,
        events: mpsc::UnboundedSender<Event>,
    }

    impl Slot {
        fn hold(self: &Arc<Self>, wanted: Route) -> Option<Lease> {
            let mut held = self.held.lock().unwrap();
            let (route, holders) = held.get_or_insert_with(|| (wanted.clone(), 0));
            if route != &wanted {
                return None;
            }
            *holders += 1;
            let _ = self.events.send(Event::Held(wanted.clone()));
            Some(Lease {
                slot: self.clone(),
                route: wanted,
            })
        }

        fn watch(
            self: &Arc<Self>,
            focus: WindowFocus,
            conversation: ConversationId,
            route: Route,
        ) -> (watch::Sender<Option<Route>>, JoinHandle<()>) {
            let (send, routes) = watch::channel(Some(route));
            let slot = self.clone();
            let lease = tokio::spawn(async move {
                follow_visible_route(
                    conversation,
                    focus,
                    routes,
                    slot.changed.subscribe(),
                    |wanted| slot.hold(wanted),
                )
                .await;
            });
            (send, lease)
        }
    }

    struct Lease {
        slot: Arc<Slot>,
        route: Route,
    }

    impl Drop for Lease {
        fn drop(&mut self) {
            let mut held = self.slot.held.lock().unwrap();
            let (_, holders) = held.as_mut().unwrap();
            *holders -= 1;
            let _ = self.slot.events.send(Event::Released(self.route.clone()));
            if *holders == 0 {
                *held = None;
                self.slot.changed.send_modify(|count| *count += 1);
            }
        }
    }

    fn route(conversation: &ConversationId, peer: u8) -> Route {
        Route {
            conversation: conversation.clone(),
            peer,
        }
    }

    fn window(conversation: ConversationId) -> WorkspaceWindow {
        WorkspaceWindow::new(
            WindowArrangement::Columns,
            true,
            true,
            WindowShowing::Panes,
            WindowPanel::new(false, vec![], None).unwrap(),
            vec![WindowColumn::new(
                100,
                vec![WindowPane::new(100, true, PaneContent::Conversation(conversation)).unwrap()],
            )
            .unwrap()],
        )
        .unwrap()
    }

    async fn event(events: &mut mpsc::UnboundedReceiver<Event>) -> Event {
        timeout(Duration::from_secs(2), events.recv())
            .await
            .unwrap()
            .unwrap()
    }

    #[tokio::test]
    async fn only_the_focused_scope_is_held_while_warm_views_survive_close() {
        let a = ConversationId::new("0b3b8f0e-6f43-4a51-9d55-0e7e4f7f8a11").unwrap();
        let b = ConversationId::new("1c4c9f1f-7054-4b62-8e66-1f8f5f8f9b22").unwrap();
        let route_a = route(&a, 1);
        let route_b = route(&b, 2);

        let windows = WorkspaceWindows::new();
        let (window_slot, _commands) = windows.open(
            OrganizationId::new("org").unwrap(),
            PrincipalId::new("owner").unwrap(),
            1,
        );
        let focus = windows.focus(
            OrganizationId::new("org").unwrap(),
            PrincipalId::new("owner").unwrap(),
            1,
        );
        let (send_events, mut events) = mpsc::unbounded_channel();
        let slot = Arc::new(Slot {
            held: Mutex::new(None),
            changed: watch::channel(0).0,
            events: send_events,
        });
        let (warm_a, worker_a) = slot.watch(focus.clone(), a.clone(), route_a.clone());
        let (warm_b, worker_b) = slot.watch(focus.clone(), b.clone(), route_b.clone());

        window_slot.publish("window", 1, Some(window(a)));
        assert_eq!(event(&mut events).await, Event::Held(route_a.clone()));
        window_slot.publish("window", 2, Some(window(b.clone())));
        assert_eq!(event(&mut events).await, Event::Released(route_a));
        assert_eq!(event(&mut events).await, Event::Held(route_b.clone()));

        let (other_b, worker_other) = slot.watch(focus.clone(), b.clone(), route_b.clone());
        assert_eq!(event(&mut events).await, Event::Held(route_b.clone()));
        drop(other_b);
        assert_eq!(event(&mut events).await, Event::Released(route_b.clone()));
        worker_other.await.unwrap();
        assert_eq!(
            slot.held.lock().unwrap().as_ref(),
            Some(&(route_b.clone(), 1))
        );

        window_slot.publish("window", 3, None);
        assert_eq!(event(&mut events).await, Event::Released(route_b.clone()));
        assert!(!warm_a.is_closed());
        assert!(!warm_b.is_closed());

        window_slot.publish("window", 4, Some(window(b)));
        assert_eq!(event(&mut events).await, Event::Held(route_b.clone()));
        drop(window_slot);
        assert_eq!(event(&mut events).await, Event::Released(route_b));
        assert!(!warm_b.is_closed());

        drop((warm_a, warm_b));
        worker_a.await.unwrap();
        worker_b.await.unwrap();
    }
}
