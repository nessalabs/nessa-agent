//! Each connection's window is held while the connection is open, the
//! newest revision wins however the publications arrive, and nobody reads
//! another person's windows.
use super::*;
use nessa_workspace_windows::{
    PaneContent, WindowAction, WindowArrangement, WindowColumn, WindowPane, WindowPanel,
    WindowShowing,
};

fn focus_of(slot: &WindowSlot) -> WindowFocus {
    let (organization, principal) = slot.owner.clone();
    slot.windows.focus(organization, principal, slot.id)
}

fn window(sidebar: bool) -> WorkspaceWindow {
    WorkspaceWindow::new(
        WindowArrangement::Columns,
        sidebar,
        true,
        WindowShowing::Panes,
        WindowPanel::new(false, vec![], None).unwrap(),
        vec![WindowColumn::new(
            100,
            vec![WindowPane::new(100, true, PaneContent::Draft).unwrap()],
        )
        .unwrap()],
    )
    .unwrap()
}

fn owner(name: &str) -> (OrganizationId, PrincipalId) {
    (
        OrganizationId::new("org").unwrap(),
        PrincipalId::new(name).unwrap(),
    )
}

fn sidebars(windows: &WorkspaceWindows, name: &str) -> Vec<(u64, bool)> {
    let (org, principal) = owner(name);
    windows
        .of(&org, &principal)
        .iter()
        .map(|published| (published.revision, published.window.sidebar()))
        .collect()
}

const A: &str = "0b3b8f0e-6f43-4a51-9d55-0e7e4f7f8a11";
const B: &str = "1c4c9f1f-7054-4b62-8e66-1f8f5f8f9b22";

#[test]
fn a_window_is_held_from_its_publication_until_its_connection_closes() {
    let windows = WorkspaceWindows::new();
    let (org, principal) = owner("owner");
    let first = windows.open(org.clone(), principal.clone(), 1).0;
    // Connected, nothing said yet: no window to read.
    assert!(sidebars(&windows, "owner").is_empty());
    assert_eq!(
        first.publish(A, 1, Some(window(true))),
        WindowPublished {
            revision: 1,
            applied: true
        }
    );
    let second = windows.open(org, principal, 2).0;
    second.publish(B, 1, Some(window(false)));
    // The most recently published first.
    assert_eq!(sidebars(&windows, "owner"), [(1, false), (1, true)]);
    // A publication with no window withdraws it, and the place stays.
    second.publish(B, 2, None);
    assert_eq!(sidebars(&windows, "owner"), [(1, true)]);
    second.publish(B, 3, Some(window(true)));
    drop(first);
    assert_eq!(sidebars(&windows, "owner"), [(3, true)]);
    drop(second);
    assert!(sidebars(&windows, "owner").is_empty());
    assert!(
        windows.lock().is_empty(),
        "a closed owner leaves nothing behind"
    );
}

#[test]
fn the_newest_revision_wins_whichever_arrives_last() {
    let windows = WorkspaceWindows::new();
    let (org, principal) = owner("owner");
    let slot = windows.open(org, principal, 3).0;
    slot.publish(A, 5, Some(window(true)));
    assert_eq!(
        slot.publish(A, 4, Some(window(false))),
        WindowPublished {
            revision: 5,
            applied: false
        }
    );
    assert_eq!(sidebars(&windows, "owner"), [(5, true)]);
    // The same revision again is the same word, and applies.
    assert!(slot.publish(A, 5, Some(window(false))).applied);
    assert_eq!(sidebars(&windows, "owner"), [(5, false)]);
}

#[test]
fn a_window_that_reconnects_is_one_window_not_two() {
    let windows = WorkspaceWindows::new();
    let (org, principal) = owner("owner");
    // The connection a window left behind, not yet seen to close.
    let stale = windows.open(org.clone(), principal.clone(), 4).0;
    stale.publish(A, 4, Some(window(true)));
    let fresh = windows.open(org, principal, 5).0;
    fresh.publish(A, 5, Some(window(false)));
    assert_eq!(sidebars(&windows, "owner"), [(5, false)]);
    // A late answer on the old connection says less than the window's newest.
    assert_eq!(
        stale.publish(A, 4, Some(window(true))),
        WindowPublished {
            revision: 5,
            applied: false
        }
    );
    assert_eq!(sidebars(&windows, "owner"), [(5, false)]);
    // Withdrawn on its new connection, it is withdrawn, whatever the old one held.
    fresh.publish(A, 6, None);
    assert!(sidebars(&windows, "owner").is_empty());
    fresh.publish(A, 7, Some(window(false)));
    // The window closes on its new connection: the old one says nothing for it.
    drop(fresh);
    assert!(sidebars(&windows, "owner").is_empty());
    drop(stale);
}

async fn next_focus(
    focus: &WindowFocus,
    previous: Option<FocusedConversation>,
) -> Option<FocusedConversation> {
    tokio::time::timeout(std::time::Duration::from_secs(2), focus.changed(&previous))
        .await
        .unwrap();
    focus.current()
}

fn chat_window(focused: &ConversationId, showing: WindowShowing) -> WorkspaceWindow {
    WorkspaceWindow::new(
        WindowArrangement::Columns,
        true,
        true,
        showing,
        WindowPanel::new(false, vec![], None).unwrap(),
        vec![WindowColumn::new(
            100,
            vec![WindowPane::new(100, true, PaneContent::Conversation(focused.clone())).unwrap()],
        )
        .unwrap()],
    )
    .unwrap()
}

#[tokio::test]
async fn window_focus_tracks_replacement_and_withdrawal_on_its_own_slot() {
    let windows = WorkspaceWindows::new();
    let (org, principal) = owner("owner");
    let first = windows.open(org.clone(), principal.clone(), 6).0;
    let second = windows.open(org.clone(), principal.clone(), 7).0;
    let focus = focus_of(&first);
    let other = focus_of(&second);
    let a = ConversationId::new(A).unwrap();
    let b = ConversationId::new(B).unwrap();

    assert_eq!(focus.current(), None);
    second.publish(B, 1, Some(chat_window(&b, WindowShowing::Panes)));
    assert_eq!(focus.current(), None);
    assert_eq!(other.current().unwrap().conversation(), &b);

    first.publish(A, 1, Some(chat_window(&a, WindowShowing::Panes)));
    let focused_a = next_focus(&focus, None).await.unwrap();
    assert_eq!(focused_a.conversation(), &a);
    first.publish(A, 2, Some(chat_window(&b, WindowShowing::Panes)));
    let focused_b = next_focus(&focus, Some(focused_a)).await.unwrap();
    assert_eq!(focused_b.conversation(), &b);

    first.publish(A, 3, Some(chat_window(&b, WindowShowing::Agents)));
    assert_eq!(next_focus(&focus, Some(focused_b)).await, None);
    first.publish(A, 4, Some(chat_window(&b, WindowShowing::Panes)));
    let restored_b = focus.current().unwrap();
    assert_eq!(restored_b.conversation(), &b);

    let replacement = windows.open(org, principal, 8).0;
    replacement.publish(A, 5, Some(chat_window(&b, WindowShowing::Panes)));
    assert_eq!(next_focus(&focus, Some(restored_b)).await, None);
    assert!(
        !first
            .publish(A, 4, Some(chat_window(&a, WindowShowing::Panes)))
            .applied
    );
    assert_eq!(focus.current(), None);

    let newest = focus_of(&replacement);
    let shown_b = newest.current();
    drop(replacement);
    assert_eq!(next_focus(&newest, shown_b).await, None);
    assert_eq!(other.current().unwrap().conversation(), &b);
}

#[test]
fn an_old_focus_loses_its_lease_before_the_observer_runs() {
    struct Notice(Arc<std::sync::atomic::AtomicBool>);
    impl Drop for Notice {
        fn drop(&mut self) {
            self.0.store(true, Ordering::SeqCst);
        }
    }

    let windows = WorkspaceWindows::new();
    let (org, principal) = owner("owner");
    let slot = windows.open(org.clone(), principal.clone(), 9).0;
    let other_slot = windows.open(org.clone(), principal.clone(), 10).0;
    let focus = focus_of(&slot);
    let a = ConversationId::new(A).unwrap();
    let shown = chat_window(&a, WindowShowing::Panes);
    slot.publish(A, 1, Some(shown.clone()));
    let previous = focus.current().unwrap();
    let retired = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let stale = focus
        .hold(&previous, || Some(Notice(retired.clone())))
        .unwrap();

    other_slot.publish(B, 1, Some(shown.clone()));
    let other_focus = focus_of(&other_slot);
    let retired_other = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let other = other_focus
        .hold(&other_focus.current().unwrap(), || {
            Some(Notice(retired_other.clone()))
        })
        .unwrap();

    slot.publish(A, 2, None);
    assert!(
        retired.load(Ordering::SeqCst),
        "the published close released the lease before the observer or handle dropped"
    );
    assert!(!retired_other.load(Ordering::SeqCst));
    slot.publish(A, 3, Some(shown.clone()));
    let current = focus.current().unwrap();
    assert_eq!(current.conversation(), previous.conversation());
    assert_ne!(current, previous);
    assert!(focus
        .hold::<Notice>(&previous, || panic!("stale focus acquired"))
        .is_none());

    let retired_next = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let fresh = focus
        .hold(&current, || Some(Notice(retired_next.clone())))
        .unwrap();
    drop(stale);
    assert!(!retired_next.load(Ordering::SeqCst));
    let replacement = windows.open(org, principal, 11).0;
    replacement.publish(A, 4, Some(shown));
    assert!(retired_next.load(Ordering::SeqCst));
    assert!(!retired_other.load(Ordering::SeqCst));
    drop(fresh);
    drop(slot);
    drop(replacement);
    drop(other_slot);
    assert!(retired_other.load(Ordering::SeqCst));
    drop(other);
}

#[test]
fn nobody_reads_another_persons_windows() {
    let windows = WorkspaceWindows::new();
    let (org, principal) = owner("owner");
    let slot = windows.open(org, principal, 12).0;
    slot.publish(A, 1, Some(window(true)));
    assert!(sidebars(&windows, "other").is_empty());
    let (_, owner) = owner("owner");
    assert!(windows
        .of(&OrganizationId::new("elsewhere").unwrap(), &owner)
        .is_empty());
}

fn sidebar(open: bool) -> WindowAction {
    WindowAction::Show {
        side: nessa_workspace_windows::WindowSide::Sidebar,
        open,
    }
}

#[tokio::test]
async fn a_command_goes_to_the_connection_holding_the_window_and_its_answer_comes_back() {
    let windows = WorkspaceWindows::new();
    let (org, principal) = owner("owner");
    let (stale, mut stale_commands) = windows.open(org.clone(), principal.clone(), 13);
    let (fresh, mut fresh_commands) = windows.open(org.clone(), principal.clone(), 14);
    stale.publish(A, 1, Some(window(true)));
    // The window came back on another connection: that one holds it now.
    fresh.publish(A, 2, Some(window(true)));
    let answered = windows
        .command(&org, &principal, A, sidebar(false))
        .unwrap();
    let command = fresh_commands.try_recv().unwrap();
    assert_eq!(command.window_id, A);
    assert_eq!(command.action, sidebar(false));
    assert!(stale_commands.try_recv().is_err());
    // Only the connection that was asked settles it, and only for its window.
    assert!(!stale.answer(A, command.id, WindowAnswer::Applied { revision: 3 }));
    assert!(!fresh.answer(B, command.id, WindowAnswer::Applied { revision: 3 }));
    assert!(fresh.answer(A, command.id, WindowAnswer::Applied { revision: 3 }));
    assert_eq!(
        answered.await.unwrap(),
        WindowAnswer::Applied { revision: 3 }
    );
    // Answered once.
    assert!(!fresh.answer(A, command.id, WindowAnswer::Applied { revision: 3 }));
}

#[test]
fn a_command_for_a_window_nobody_holds_is_refused() {
    let windows = WorkspaceWindows::new();
    let (org, principal) = owner("owner");
    assert_eq!(
        windows
            .command(&org, &principal, A, sidebar(true))
            .unwrap_err(),
        CommandRefusal::Gone
    );
    let (slot, _commands) = windows.open(org.clone(), principal.clone(), 15);
    slot.publish(A, 1, Some(window(true)));
    // Another person's window is not theirs to change.
    let (_, stranger) = owner("stranger");
    assert_eq!(
        windows
            .command(&org, &stranger, A, sidebar(true))
            .unwrap_err(),
        CommandRefusal::Gone
    );
    // Withdrawn, it shows nothing to change.
    slot.publish(A, 2, None);
    assert_eq!(
        windows
            .command(&org, &principal, A, sidebar(true))
            .unwrap_err(),
        CommandRefusal::Gone
    );
}

#[tokio::test]
async fn a_window_that_stops_answering_is_busy_and_its_closing_ends_every_wait() {
    let windows = WorkspaceWindows::new();
    let (org, principal) = owner("owner");
    let (slot, commands) = windows.open(org.clone(), principal.clone(), 16);
    slot.publish(A, 1, Some(window(true)));
    let waits: Vec<_> = (0..MAX_WINDOW_COMMANDS)
        .map(|_| windows.command(&org, &principal, A, sidebar(true)).unwrap())
        .collect();
    assert_eq!(
        windows
            .command(&org, &principal, A, sidebar(true))
            .unwrap_err(),
        CommandRefusal::Busy
    );
    drop(commands);
    drop(slot);
    for wait in waits {
        assert!(wait.await.is_err());
    }
}

#[tokio::test]
async fn a_wait_for_a_revision_ends_once_it_is_published() {
    let windows = WorkspaceWindows::new();
    let (org, principal) = owner("owner");
    let (slot, _commands) = windows.open(org.clone(), principal.clone(), 17);
    slot.publish(A, 1, Some(window(true)));
    let waiting = {
        let windows = windows.clone();
        let (org, principal) = (org.clone(), principal.clone());
        tokio::spawn(async move { windows.published(&org, &principal, A, 2).await })
    };
    tokio::task::yield_now().await;
    assert!(!waiting.is_finished());
    slot.publish(A, 2, Some(window(false)));
    assert!(
        tokio::time::timeout(std::time::Duration::from_secs(5), waiting)
            .await
            .unwrap()
            .unwrap()
    );
    // Already held: no wait at all.
    assert!(windows.published(&org, &principal, A, 1).await);
    // Its connection closes while a wait is on: the wait hears it is gone.
    let waiting = {
        let windows = windows.clone();
        let (org, principal) = (org.clone(), principal.clone());
        tokio::spawn(async move { windows.published(&org, &principal, A, 3).await })
    };
    tokio::task::yield_now().await;
    drop(slot);
    assert!(
        !tokio::time::timeout(std::time::Duration::from_secs(5), waiting)
            .await
            .unwrap()
            .unwrap()
    );
}
