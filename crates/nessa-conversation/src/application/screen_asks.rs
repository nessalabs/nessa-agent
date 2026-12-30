use nessa_workspace_windows::{ScreenAction, ScreenAnswer, ScreenTold};
use std::{
    collections::{HashMap, VecDeque},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};
use tokio::sync::{mpsc, oneshot};

pub const MAX_SCREEN_ASKS: usize = 5;
pub const MAX_SCREEN_TURNS: usize = 16;
const TOLD_ROOM: usize = MAX_SCREEN_ASKS + 2 * MAX_SCREEN_TURNS;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAsked {
    Gone,
    Busy,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubmittedScreen {
    pub app: String,
    pub field: bool,
    pub connection: u64,
}

#[derive(Default)]
pub struct ScreenAsks {
    desk: Mutex<Desk>,
}

#[derive(Default)]
struct Desk {
    asked: u64,
    panels: HashMap<u64, Panel>,
    turns: VecDeque<(String, SubmittedScreen)>,
}

struct Panel {
    told: mpsc::Sender<ScreenTold>,
    owed: HashMap<u64, (String, oneshot::Sender<ScreenAnswer>)>,
}

impl Desk {
    fn screen(&self, execution: &str) -> Option<&SubmittedScreen> {
        let turn = self.turns.iter().find(|(turn, _)| turn == execution);
        turn.map(|(_, screen)| screen)
    }

    fn end(&mut self, at: usize) {
        let Some((execution, screen)) = self.turns.remove(at) else {
            return;
        };
        if let Some(panel) = self.panels.get_mut(&screen.connection) {
            panel.owed.retain(|_, (turn, _)| *turn != execution);
            let _ = panel.told.try_send(ScreenTold::Ended { execution });
        }
    }
}

impl ScreenAsks {
    fn desk(&self) -> MutexGuard<'_, Desk> {
        self.desk.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn open(self: &Arc<Self>, connection: u64) -> (ScreenSlot, mpsc::Receiver<ScreenTold>) {
        let (told, telling) = mpsc::channel(TOLD_ROOM);
        let panel = Panel {
            told,
            owed: HashMap::new(),
        };
        self.desk().panels.insert(connection, panel);
        let asks = self.clone();
        (ScreenSlot { asks, connection }, telling)
    }

    pub fn offer(&self, execution: &str, screen: SubmittedScreen) -> bool {
        let mut desk = self.desk();
        if desk.screen(execution).is_some() || !desk.panels.contains_key(&screen.connection) {
            return false;
        }
        let of_panel = |turn: &(String, SubmittedScreen)| turn.1.connection == screen.connection;
        if desk.turns.iter().filter(|turn| of_panel(turn)).count() >= MAX_SCREEN_TURNS {
            if let Some(oldest) = desk.turns.iter().position(of_panel) {
                desk.end(oldest);
            }
        }
        desk.turns.push_back((execution.to_owned(), screen));
        true
    }

    pub fn offered(&self, execution: &str) -> Option<SubmittedScreen> {
        self.desk().screen(execution).cloned()
    }

    pub fn over(&self, execution: &str) {
        let mut desk = self.desk();
        if let Some(at) = desk.turns.iter().position(|(turn, _)| turn == execution) {
            desk.end(at);
        }
    }

    pub fn ask(
        &self,
        execution: &str,
        action: ScreenAction,
    ) -> Result<oneshot::Receiver<ScreenAnswer>, NotAsked> {
        let mut desk = self.desk();
        let connection = desk.screen(execution).ok_or(NotAsked::Gone)?.connection;
        desk.asked += 1;
        let id = desk.asked;
        let panel = desk.panels.get_mut(&connection).ok_or(NotAsked::Gone)?;
        panel.owed.retain(|_, (_, answer)| !answer.is_closed());
        if panel.owed.len() >= MAX_SCREEN_ASKS {
            return Err(NotAsked::Busy);
        }
        let told = ScreenTold::Asked {
            id,
            execution: execution.to_owned(),
            action,
        };
        panel.told.try_send(told).map_err(|error| match error {
            mpsc::error::TrySendError::Full(_) => NotAsked::Busy,
            mpsc::error::TrySendError::Closed(_) => NotAsked::Gone,
        })?;
        let (answer, answered) = oneshot::channel();
        panel.owed.insert(id, (execution.to_owned(), answer));
        Ok(answered)
    }
}

pub struct ScreenSlot {
    asks: Arc<ScreenAsks>,
    connection: u64,
}

impl ScreenSlot {
    pub fn answer(&self, id: u64, answer: ScreenAnswer) -> bool {
        let mut desk = self.asks.desk();
        let owed = desk.panels.get_mut(&self.connection);
        let waiting = owed.and_then(|panel| panel.owed.remove(&id));
        waiting.is_some_and(|(_, waiting)| waiting.send(answer).is_ok())
    }
}

impl Drop for ScreenSlot {
    fn drop(&mut self) {
        let mut desk = self.asks.desk();
        desk.panels.remove(&self.connection);
        desk.turns
            .retain(|(_, screen)| screen.connection != self.connection);
    }
}

pub struct OfferedScreen {
    asks: Arc<ScreenAsks>,
    execution: Option<String>,
}

impl OfferedScreen {
    pub fn new(asks: Arc<ScreenAsks>, execution: &str, screen: SubmittedScreen) -> Self {
        let execution = asks.offer(execution, screen).then(|| execution.to_owned());
        Self { asks, execution }
    }

    pub fn sent(mut self) {
        self.execution = None;
    }
}

impl Drop for OfferedScreen {
    fn drop(&mut self) {
        if let Some(execution) = &self.execution {
            self.asks.over(execution);
        }
    }
}

#[cfg(test)]
#[path = "../../tests/conversation/screen_asks.rs"]
mod tests;
