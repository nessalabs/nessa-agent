use nessa_conversation_core::ConversationId;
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
    pub connection: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScreenTurn {
    pub conversation: ConversationId,
    pub execution: String,
}

#[derive(Default)]
pub struct ScreenAsks {
    desk: Mutex<Desk>,
}

#[derive(Default)]
struct Desk {
    asked: u64,
    panels: HashMap<u64, Panel>,
    turns: VecDeque<(ScreenTurn, SubmittedScreen)>,
}

struct Panel {
    told: mpsc::Sender<ScreenTold>,
    owed: HashMap<u64, (ScreenTurn, oneshot::Sender<ScreenAnswer>)>,
}

impl Desk {
    fn screen(&self, asked: &ScreenTurn) -> Option<&SubmittedScreen> {
        let turn = self.turns.iter().find(|(turn, _)| turn == asked);
        turn.map(|(_, screen)| screen)
    }

    fn end(&mut self, at: usize) {
        let Some((ended, screen)) = self.turns.remove(at) else {
            return;
        };
        if let Some(panel) = self.panels.get_mut(&screen.connection) {
            panel.owed.retain(|_, (turn, _)| *turn != ended);
            let execution = ended.execution;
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

    pub fn offer(&self, turn: &ScreenTurn, screen: SubmittedScreen) -> bool {
        let mut desk = self.desk();
        if desk.screen(turn).is_some() || !desk.panels.contains_key(&screen.connection) {
            return false;
        }
        let of_panel =
            |each: &(ScreenTurn, SubmittedScreen)| each.1.connection == screen.connection;
        if desk.turns.iter().filter(|each| of_panel(each)).count() >= MAX_SCREEN_TURNS {
            if let Some(oldest) = desk.turns.iter().position(of_panel) {
                desk.end(oldest);
            }
        }
        desk.turns.push_back((turn.clone(), screen));
        true
    }

    pub fn offered(&self, turn: &ScreenTurn) -> Option<SubmittedScreen> {
        self.desk().screen(turn).cloned()
    }

    pub fn over(&self, ended: &ScreenTurn) {
        let mut desk = self.desk();
        if let Some(at) = desk.turns.iter().position(|(turn, _)| turn == ended) {
            desk.end(at);
        }
    }

    pub fn let_go(&self, conversation: &ConversationId) {
        let mut desk = self.desk();
        let of_chat = |each: &(ScreenTurn, _)| each.0.conversation == *conversation;
        while let Some(at) = desk.turns.iter().position(of_chat) {
            desk.end(at);
        }
    }

    pub fn ask(
        &self,
        turn: &ScreenTurn,
        action: ScreenAction,
    ) -> Result<oneshot::Receiver<ScreenAnswer>, NotAsked> {
        let mut desk = self.desk();
        let connection = desk.screen(turn).ok_or(NotAsked::Gone)?.connection;
        desk.asked += 1;
        let id = desk.asked;
        let panel = desk.panels.get_mut(&connection).ok_or(NotAsked::Gone)?;
        panel.owed.retain(|_, (_, answer)| !answer.is_closed());
        if panel.owed.len() >= MAX_SCREEN_ASKS {
            return Err(NotAsked::Busy);
        }
        let told = ScreenTold::Asked {
            id,
            execution: turn.execution.clone(),
            action,
        };
        panel.told.try_send(told).map_err(|error| match error {
            mpsc::error::TrySendError::Full(_) => NotAsked::Busy,
            mpsc::error::TrySendError::Closed(_) => NotAsked::Gone,
        })?;
        let (answer, answered) = oneshot::channel();
        panel.owed.insert(id, (turn.clone(), answer));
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
    turn: Option<ScreenTurn>,
}

impl OfferedScreen {
    pub fn new(asks: Arc<ScreenAsks>, turn: ScreenTurn, screen: SubmittedScreen) -> Self {
        let turn = asks.offer(&turn, screen).then_some(turn);
        Self { asks, turn }
    }

    pub fn sent(mut self) {
        self.turn = None;
    }
}

impl Drop for OfferedScreen {
    fn drop(&mut self) {
        if let Some(turn) = &self.turn {
            self.asks.over(turn);
        }
    }
}

#[cfg(test)]
#[path = "../../tests/conversation/screen_asks.rs"]
mod tests;
