use nessa_auth_ports::{domain::OrganizationId, domain::PrincipalId};
use nessa_conversation_core::ConversationId;
use nessa_workspace_windows::{
    PaneContent, PublishedWindow, WindowAction, WindowAnswer, WindowCommand, WindowPublished,
    WindowShowing, WorkspaceWindow,
};
use std::{
    collections::{BTreeMap, HashMap},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex, MutexGuard,
    },
};
use tokio::sync::{mpsc, oneshot, Notify};

pub const MAX_WINDOW_COMMANDS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandRefusal {
    Gone,
    Busy,
}

type Owner = (OrganizationId, PrincipalId);

#[derive(Default)]
pub struct WorkspaceWindows {
    focus_holds: AtomicU64,
    published: AtomicU64,
    commands: AtomicU64,
    windows: Mutex<HashMap<Owner, BTreeMap<u64, Publication>>>,
    publications: Notify,
}

struct Publication {
    said: Option<Said>,
    window: Option<Arc<WorkspaceWindow>>,
    focus_generation: u64,
    focus_holds: HashMap<u64, Box<dyn Send>>,
    commands: mpsc::Sender<WindowCommand>,
    owed: HashMap<u64, (String, oneshot::Sender<WindowAnswer>)>,
}

struct Said {
    id: String,
    revision: u64,
    at: u64,
}

impl WorkspaceWindows {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn open(
        self: &Arc<Self>,
        organization: OrganizationId,
        principal: PrincipalId,
        connection: u64,
    ) -> (WindowSlot, mpsc::Receiver<WindowCommand>) {
        let id = connection;
        let owner = (organization, principal);
        let (commands, receiver) = mpsc::channel(MAX_WINDOW_COMMANDS);
        self.lock().entry(owner.clone()).or_default().insert(
            id,
            Publication {
                said: None,
                window: None,
                focus_generation: 0,
                focus_holds: HashMap::new(),
                commands,
                owed: HashMap::new(),
            },
        );
        (
            WindowSlot {
                windows: self.clone(),
                owner,
                id,
            },
            receiver,
        )
    }

    pub fn focus(
        self: &Arc<Self>,
        organization: OrganizationId,
        principal: PrincipalId,
        connection: u64,
    ) -> WindowFocus {
        WindowFocus {
            windows: self.clone(),
            owner: (organization, principal),
            id: connection,
        }
    }

    pub fn command(
        &self,
        organization: &OrganizationId,
        principal: &PrincipalId,
        window_id: &str,
        action: WindowAction,
    ) -> Result<oneshot::Receiver<WindowAnswer>, CommandRefusal> {
        let mut windows = self.lock();
        let owned = windows
            .get_mut(&(organization.clone(), principal.clone()))
            .ok_or(CommandRefusal::Gone)?;
        let holder = owned
            .values_mut()
            .filter(|publication| {
                publication.window.is_some()
                    && publication
                        .said
                        .as_ref()
                        .is_some_and(|said| said.id == window_id)
            })
            .max_by_key(|publication| {
                let said = publication.said.as_ref().expect("filtered on said");
                (said.revision, said.at)
            })
            .ok_or(CommandRefusal::Gone)?;
        holder.owed.retain(|_, (_, answer)| !answer.is_closed());
        if holder.owed.len() >= MAX_WINDOW_COMMANDS {
            return Err(CommandRefusal::Busy);
        }
        let id = self.commands.fetch_add(1, Ordering::Relaxed);
        let command = WindowCommand {
            id,
            window_id: window_id.to_owned(),
            action,
        };
        match holder.commands.try_send(command) {
            Ok(()) => {}
            Err(mpsc::error::TrySendError::Full(_)) => return Err(CommandRefusal::Busy),
            Err(mpsc::error::TrySendError::Closed(_)) => return Err(CommandRefusal::Gone),
        }
        let (answer, answered) = oneshot::channel();
        holder.owed.insert(id, (window_id.to_owned(), answer));
        Ok(answered)
    }

    pub async fn published(
        &self,
        organization: &OrganizationId,
        principal: &PrincipalId,
        window_id: &str,
        revision: u64,
    ) -> bool {
        loop {
            let notified = self.publications.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            let held = self
                .of(organization, principal)
                .into_iter()
                .find(|window| window.id == window_id)
                .map(|window| window.revision);
            match held {
                Some(held) if held >= revision => return true,
                None => return false,
                Some(_) => notified.await,
            }
        }
    }

    pub fn of(
        &self,
        organization: &OrganizationId,
        principal: &PrincipalId,
    ) -> Vec<PublishedWindow> {
        let windows = self.lock();
        let Some(owned) = windows.get(&(organization.clone(), principal.clone())) else {
            return Vec::new();
        };
        let mut shown: Vec<(u64, PublishedWindow)> = latest_windows(owned)
            .into_values()
            .filter_map(|(_, said, publication)| {
                let window = publication.window.as_ref()?;
                Some((
                    said.at,
                    PublishedWindow {
                        id: said.id.clone(),
                        revision: said.revision,
                        window: window.clone(),
                    },
                ))
            })
            .collect();
        shown.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
        shown.into_iter().map(|(_, window)| window).collect()
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<Owner, BTreeMap<u64, Publication>>> {
        self.windows
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

fn latest_windows(owned: &BTreeMap<u64, Publication>) -> HashMap<&str, (u64, &Said, &Publication)> {
    let mut latest: HashMap<&str, (u64, &Said, &Publication)> = HashMap::new();
    for (&slot, publication) in owned {
        let Some(said) = &publication.said else {
            continue;
        };
        let newer = latest
            .get(said.id.as_str())
            .is_none_or(|(_, held, _)| (held.revision, held.at) < (said.revision, said.at));
        if newer {
            latest.insert(&said.id, (slot, said, publication));
        }
    }
    latest
}

pub struct WindowSlot {
    windows: Arc<WorkspaceWindows>,
    owner: Owner,
    id: u64,
}

#[derive(Clone)]
pub struct WindowFocus {
    windows: Arc<WorkspaceWindows>,
    owner: Owner,
    id: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FocusedConversation {
    conversation: ConversationId,
    generation: u64,
}

impl FocusedConversation {
    pub fn conversation(&self) -> &ConversationId {
        &self.conversation
    }
}

fn focused(window: Option<&WorkspaceWindow>) -> Option<&ConversationId> {
    let window = window?;
    if window.showing() != &WindowShowing::Panes {
        return None;
    }
    let pane = window
        .columns()
        .iter()
        .flat_map(|column| column.panes())
        .find(|pane| pane.focused())?;
    match pane.content() {
        PaneContent::Conversation(id) => Some(id),
        _ => None,
    }
}

pub struct WindowFocusHold {
    focus: WindowFocus,
    generation: u64,
    id: u64,
}

impl Drop for WindowFocusHold {
    fn drop(&mut self) {
        let mut windows = self.focus.windows.lock();
        if let Some(publication) = windows
            .get_mut(&self.focus.owner)
            .and_then(|owned| owned.get_mut(&self.focus.id))
            .filter(|publication| publication.focus_generation == self.generation)
        {
            publication.focus_holds.remove(&self.id);
        }
    }
}

impl WindowFocus {
    fn current_in(&self, owned: &BTreeMap<u64, Publication>) -> Option<FocusedConversation> {
        let id = &owned.get(&self.id)?.said.as_ref()?.id;
        let latest = latest_windows(owned);
        let (slot, _, publication) = latest.get(id.as_str())?;
        if *slot != self.id {
            return None;
        }
        Some(FocusedConversation {
            conversation: focused(publication.window.as_deref())?.clone(),
            generation: publication.focus_generation,
        })
    }

    pub fn current(&self) -> Option<FocusedConversation> {
        let windows = self.windows.lock();
        self.current_in(windows.get(&self.owner)?)
    }

    pub async fn changed(&self, previous: &Option<FocusedConversation>) {
        loop {
            let notified = self.windows.publications.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            if &self.current() != previous {
                return;
            }
            notified.await;
        }
    }

    pub fn hold<Lease: Send + 'static>(
        &self,
        focus: &FocusedConversation,
        acquire: impl FnOnce() -> Option<Lease>,
    ) -> Option<WindowFocusHold> {
        let mut windows = self.windows.lock();
        let owned = windows.get_mut(&self.owner)?;
        if self.current_in(owned).as_ref() != Some(focus) {
            return None;
        }
        let lease = acquire()?;
        let id = self.windows.focus_holds.fetch_add(1, Ordering::Relaxed);
        owned
            .get_mut(&self.id)?
            .focus_holds
            .insert(id, Box::new(lease));
        Some(WindowFocusHold {
            focus: self.clone(),
            generation: focus.generation,
            id,
        })
    }
}

impl WindowSlot {
    pub fn publish(
        &self,
        id: &str,
        revision: u64,
        window: Option<WorkspaceWindow>,
    ) -> WindowPublished {
        let mut windows = self.windows.lock();
        let at = self.windows.published.fetch_add(1, Ordering::Relaxed);
        let owned = windows
            .get_mut(&self.owner)
            .expect("a slot's place lives until the slot is dropped");
        let newest = owned
            .values()
            .filter_map(|other| other.said.as_ref())
            .filter(|said| said.id == id)
            .map(|said| said.revision)
            .max();
        if let Some(held) = newest.filter(|held| *held > revision) {
            return WindowPublished {
                revision: held,
                applied: false,
            };
        }
        for (slot, other) in owned.iter_mut() {
            let Some(said) = other.said.as_ref() else {
                continue;
            };
            if *slot != self.id && said.id == id && said.revision <= revision {
                other.focus_generation = at;
                other.focus_holds.clear();
                if said.revision < revision {
                    other.said = None;
                    other.window = None;
                }
            }
        }
        let publication = owned
            .get_mut(&self.id)
            .expect("a slot's place lives until the slot is dropped");
        let same_window = publication.said.as_ref().is_some_and(|said| said.id == id);
        if !same_window || focused(publication.window.as_deref()) != focused(window.as_ref()) {
            publication.focus_generation = at;
            publication.focus_holds.clear();
        }
        publication.said = Some(Said {
            id: id.to_owned(),
            revision,
            at,
        });
        publication.window = window.map(Arc::new);
        drop(windows);
        self.windows.publications.notify_waiters();
        WindowPublished {
            revision,
            applied: true,
        }
    }

    pub fn answer(&self, window_id: &str, command: u64, answer: WindowAnswer) -> bool {
        let mut windows = self.windows.lock();
        let Some(owed) = windows
            .get_mut(&self.owner)
            .and_then(|owned| owned.get_mut(&self.id))
        else {
            return false;
        };
        if owed
            .owed
            .get(&command)
            .is_none_or(|(window, _)| window != window_id)
        {
            return false;
        }
        let (_, sender) = owed.owed.remove(&command).expect("checked above");
        sender.send(answer).is_ok()
    }
}

impl Drop for WindowSlot {
    fn drop(&mut self) {
        let mut windows = self.windows.lock();
        if let Some(owned) = windows.get_mut(&self.owner) {
            owned.remove(&self.id);
            if owned.is_empty() {
                windows.remove(&self.owner);
            }
        }
        drop(windows);
        self.windows.publications.notify_waiters();
    }
}

#[cfg(test)]
#[path = "../../tests/conversation/workspace_windows.rs"]
mod tests;
