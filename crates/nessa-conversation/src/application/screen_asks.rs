use super::{SCREEN_MISSED, SCREEN_OFFERED_ALL, SCREEN_OFFERED_POINT, SCREEN_SHOWN};
use nessa_agent_domain::agent_execution::{executions::ExecutionId, prompts::TurnOffer};
use nessa_agent_ports::agent_execution::sessions::TurnOffers;
use nessa_conversation_core::ConversationId;
use nessa_workspace_windows::{
    Mark, ScreenAction, ScreenAnswer, ScreenEnd, ScreenShown, ScreenSpot, ScreenTold,
};
use serde_json::{json, Value};
use std::{
    collections::{HashMap, VecDeque},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};
use tokio::sync::{mpsc, oneshot, Mutex as AsyncMutex, OwnedMutexGuard};

pub const MAX_SCREEN_ASKS: usize = 5;
pub const MAX_SCREEN_TURNS: usize = 16;
const TOLD_ROOM: usize = MAX_SCREEN_ASKS + 2 * MAX_SCREEN_TURNS;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAsked {
    Gone,
    Busy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScreenReach {
    Point,
    All,
}

impl ScreenReach {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Point => "point",
            Self::All => "all",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubmittedScreen {
    pub app: String,
    pub reach: ScreenReach,
    pub shown: Option<ScreenShown>,
    pub missed: Vec<String>,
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
    turns: VecDeque<Offered>,
}

struct Offered {
    turn: ScreenTurn,
    screen: SubmittedScreen,
    end: ScreenEnd,
    ending: mpsc::OwnedPermit<ScreenTold>,
    looking: Arc<AsyncMutex<()>>,
}

struct Panel {
    told: mpsc::Sender<ScreenTold>,
    owed: HashMap<u64, (ScreenTurn, oneshot::Sender<ScreenAnswer>)>,
    looks: VecDeque<(u64, ScreenTurn)>,
}

impl Desk {
    fn screen(&self, asked: &ScreenTurn) -> Option<&SubmittedScreen> {
        let turn = self.turns.iter().find(|each| each.turn == *asked);
        turn.map(|each| &each.screen)
    }

    fn take(&mut self, at: usize) {
        if let Some(turn) = self.turns.get_mut(at) {
            turn.end = ScreenEnd::Taken;
        }
        self.end(at);
    }

    fn end(&mut self, at: usize) {
        let Some(ended) = self.turns.remove(at) else {
            return;
        };
        if let Some(panel) = self.panels.get_mut(&ended.screen.connection) {
            panel.owed.retain(|_, (turn, _)| *turn != ended.turn);
        }
        let Offered { turn, end, .. } = ended;
        let execution = turn.execution;
        ended.ending.send(ScreenTold::Ended { execution, end });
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
            looks: VecDeque::new(),
        };
        self.desk().panels.insert(connection, panel);
        let asks = self.clone();
        (ScreenSlot { asks, connection }, telling)
    }

    pub fn offer(&self, turn: &ScreenTurn, screen: SubmittedScreen) -> bool {
        let mut desk = self.desk();
        if desk.screen(turn).is_some() {
            return false;
        }
        let told = desk
            .panels
            .get(&screen.connection)
            .map(|panel| panel.told.clone());
        let Some(ending) = told.and_then(|told| told.try_reserve_owned().ok()) else {
            return false;
        };
        let of_panel = |each: &Offered| each.screen.connection == screen.connection;
        if desk.turns.iter().filter(|each| of_panel(each)).count() >= MAX_SCREEN_TURNS {
            if let Some(oldest) = desk.turns.iter().position(of_panel) {
                desk.take(oldest);
            }
        }
        desk.turns.push_back(Offered {
            turn: turn.clone(),
            screen,
            end: ScreenEnd::Finished,
            ending,
            looking: Arc::default(),
        });
        true
    }

    pub fn offered(&self, turn: &ScreenTurn) -> Option<SubmittedScreen> {
        self.desk().screen(turn).cloned()
    }

    pub fn decline(&self, turn: ScreenTurn, screen: &SubmittedScreen) {
        if let Some(panel) = self.desk().panels.get(&screen.connection) {
            let _ = panel.told.try_send(ScreenTold::Ended {
                execution: turn.execution,
                end: ScreenEnd::Taken,
            });
        }
    }

    pub fn look(&self, asked: &ScreenTurn) -> Result<OwnedMutexGuard<()>, NotAsked> {
        let desk = self.desk();
        let turn = desk.turns.iter().find(|each| each.turn == *asked);
        let looking = turn.ok_or(NotAsked::Gone)?.looking.clone();
        looking.try_lock_owned().map_err(|_| NotAsked::Busy)
    }

    pub fn asked_person(&self, asked: &ScreenTurn, ask: &str) {
        let mut desk = self.desk();
        if let Some(offered) = desk.turns.iter_mut().find(|each| each.turn == *asked) {
            offered.end = ScreenEnd::Asked(ask.to_owned());
        }
    }

    pub fn over(&self, ended: &ScreenTurn) {
        let mut desk = self.desk();
        if let Some(at) = desk.turns.iter().position(|each| each.turn == *ended) {
            desk.end(at);
        }
    }

    pub fn let_go(&self, conversation: &ConversationId) {
        let mut desk = self.desk();
        let of_chat = |each: &Offered| each.turn.conversation == *conversation;
        while let Some(at) = desk.turns.iter().position(of_chat) {
            desk.take(at);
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
        let looks = matches!(action, ScreenAction::Look);
        let told = ScreenTold::Asked {
            id,
            execution: turn.execution.clone(),
            action: Box::new(action),
        };
        panel.told.try_send(told).map_err(|error| match error {
            mpsc::error::TrySendError::Full(_) => NotAsked::Busy,
            mpsc::error::TrySendError::Closed(_) => NotAsked::Gone,
        })?;
        if looks {
            if panel.looks.len() >= MAX_SCREEN_TURNS {
                panel.looks.pop_front();
            }
            panel.looks.push_back((id, turn.clone()));
        }
        let (answer, answered) = oneshot::channel();
        panel.owed.insert(id, (turn.clone(), answer));
        Ok(answered)
    }
}

pub struct ChatScreenOffers {
    pub asks: Arc<ScreenAsks>,
    pub conversation: ConversationId,
}

fn told_of(shown: &ScreenShown) -> Value {
    let spot = |ScreenSpot { x, y }: ScreenSpot| json!({ "x": x, "y": y });
    let plain = |words: &str| words.replace(char::is_control, " ");
    let mark = |mark: &Mark| {
        let kind = mark.kind.as_str();
        let mut told = json!({ "kind": kind, "from": spot(mark.from), "to": spot(mark.to) });
        if let Some(label) = &mark.label {
            told["label"] = json!(plain(label));
        }
        told
    };
    let mut told = json!({ "text": plain(&shown.text) });
    if let Some(body) = shown.body {
        told["body"] = json!(body.as_str());
    }
    if let Some(at) = shown.at {
        told["at"] = spot(at);
    }
    if !shown.marks.is_empty() {
        told["marks"] = shown.marks.iter().map(mark).collect();
    }
    if let Some(step) = shown.step {
        told["step"] = json!(step);
    }
    if let Some(guess) = shown.guess {
        told["guess"] = json!(guess);
    }
    told
}

impl TurnOffers for ChatScreenOffers {
    fn offer(&self, turn: &ExecutionId) -> Option<TurnOffer> {
        let offered = self.asks.offered(&ScreenTurn {
            conversation: self.conversation.clone(),
            execution: turn.as_str().to_owned(),
        })?;
        let can_use = match offered.reach {
            ScreenReach::Point => SCREEN_OFFERED_POINT,
            ScreenReach::All => SCREEN_OFFERED_ALL,
        };
        let shown = offered.shown.as_ref().map(told_of);
        let missed = (!offered.missed.is_empty()).then(|| json!(offered.missed));
        let more = [(SCREEN_SHOWN, shown), (SCREEN_MISSED, missed)];
        let mut told = TurnOffer::new(can_use).ok()?;
        for (about, what) in more {
            let with = what.map(|what| format!("{} {about}{what}", told.text()));
            if let Some(with) = with.and_then(|text| TurnOffer::new(&text).ok()) {
                told = with;
            }
        }
        Some(told)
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

    pub fn looked(&self, id: u64) -> Option<ScreenTurn> {
        let mut desk = self.asks.desk();
        let looks = &mut desk.panels.get_mut(&self.connection)?.looks;
        let at = looks.iter().position(|(look, _)| *look == id)?;
        looks.remove(at).map(|(_, turn)| turn)
    }
}

impl Drop for ScreenSlot {
    fn drop(&mut self) {
        let mut desk = self.asks.desk();
        desk.panels.remove(&self.connection);
        desk.turns
            .retain(|each| each.screen.connection != self.connection);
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

    pub fn by(
        is_owner: bool,
        asks: Arc<ScreenAsks>,
        turn: ScreenTurn,
        screen: SubmittedScreen,
    ) -> Option<Self> {
        if is_owner {
            return Some(Self::new(asks, turn, screen));
        }
        asks.decline(turn, &screen);
        None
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
