use std::{
    sync::{Arc, OnceLock},
    time::Duration,
};

use tokio::sync::{watch, Mutex};

use super::ports::{Alarms, By, ChangeProblem, Kept, NewTimer, StoreProblem, TimerId, TimerStore};
use crate::domain::{Changed, Control, Timer, RING_UP_MS};

const ASK_AGAIN: Duration = Duration::from_secs(5);

pub type ChatChanged = Arc<dyn Fn(&str) + Send + Sync>;

pub struct ViewTimers {
    store: Arc<dyn TimerStore>,
    alarms: Arc<dyn Alarms>,
    chat_changed: OnceLock<ChatChanged>,
    changes: watch::Sender<u64>,
    arming: Mutex<()>,
    rang: Mutex<Vec<Kept>>,
}

impl ViewTimers {
    pub fn new(store: Arc<dyn TimerStore>, alarms: Arc<dyn Alarms>) -> Arc<Self> {
        Arc::new(Self {
            store,
            alarms,
            chat_changed: OnceLock::new(),
            changes: watch::Sender::new(0),
            arming: Mutex::new(()),
            rang: Mutex::new(Vec::new()),
        })
    }

    pub fn when_a_chat_changes(&self, told: ChatChanged) {
        if self.chat_changed.set(told).is_err() {
            tracing::warn!("the timers already tell somebody about changed chats");
        }
    }

    pub fn changes(&self) -> watch::Receiver<u64> {
        self.changes.subscribe()
    }

    pub async fn start(&self, new: NewTimer, by: By) -> Result<Kept, StoreProblem> {
        let kept = self.store.start(new, by, self.alarms.now()).await?;
        self.arm(&kept.id).await;
        self.told(&kept.id.chat);
        Ok(kept)
    }

    pub async fn press(
        &self,
        id: &TimerId,
        control: Control,
        seen: u32,
        by: By,
    ) -> Result<Kept, ChangeProblem> {
        let now = self.alarms.now();
        let decides = Box::new(move |timer: &Timer| {
            timer
                .pressed(control, seen, now)
                .map_err(|Changed { revision }| ChangeProblem::Changed { revision })
        });
        let kept = self.store.press(id, control, by, now, decides).await?;
        self.arm(id).await;
        self.told(&id.chat);
        Ok(kept)
    }

    pub async fn cancel_now(&self, id: &TimerId, by: By) -> Result<Kept, ChangeProblem> {
        let now = self.alarms.now();
        let decides = Box::new(move |timer: &Timer| {
            let seen = timer.revision();
            Ok(timer.pressed(Control::Cancel, seen, now).unwrap_or(*timer))
        });
        let kept = self
            .store
            .press(id, Control::Cancel, by, now, decides)
            .await?;
        self.arm(id).await;
        self.told(&id.chat);
        Ok(kept)
    }

    pub fn now(&self) -> u64 {
        self.alarms.now()
    }

    pub async fn chat_went_on(&self, chat: &str, said_at: u64, by: By) -> Result<(), StoreProblem> {
        if self.store.chat_went_on(chat, said_at, by).await? {
            self.told(chat);
        }
        Ok(())
    }

    pub async fn take_away(&self, id: &TimerId) -> Result<(), StoreProblem> {
        self.store.take_away(id, self.alarms.now()).await?;
        self.arm(id).await;
        self.told(&id.chat);
        Ok(())
    }

    pub async fn erase_chat(&self, chat: &str, by: By) -> Result<(), StoreProblem> {
        for id in self.store.erase_chat(chat, by, self.alarms.now()).await? {
            self.arm(&id).await;
        }
        self.told(chat);
        Ok(())
    }

    pub async fn of_chat(&self, chat: &str) -> Result<Vec<Kept>, StoreProblem> {
        self.store.of_chat(chat).await
    }

    pub async fn rings_up(&self) -> Vec<Kept> {
        let mut rang = self.rang.lock().await;
        let now = self.alarms.now();
        match self.store.rung(now.saturating_sub(RING_UP_MS)).await {
            Ok(rung) => *rang = rung,
            Err(problem) => {
                tracing::warn!(?problem, "the timers that rang stay as last read");
            }
        }
        let up = |kept: &&Kept| kept.timer.ring_until().is_some_and(|until| now <= until);
        rang.iter().filter(up).cloned().collect()
    }

    pub async fn keep_time(&self) {
        loop {
            match self.store.running().await {
                Ok(running) => {
                    for kept in running {
                        self.arm(&kept.id).await;
                    }
                    break;
                }
                Err(problem) => {
                    tracing::warn!(?problem, "the timers are read again");
                    nessa_timer::clock::sleep(ASK_AGAIN).await;
                }
            }
        }
        loop {
            let id = self.alarms.due().await;
            match self.store.take_due(&id, self.alarms.now()).await {
                Ok(Some(_)) => self.told(&id.chat),
                Ok(None) => self.arm(&id).await,
                Err(problem) => {
                    tracing::warn!(?problem, "a timer that is due is asked about again");
                    self.later(&id);
                }
            }
        }
    }

    async fn arm(&self, id: &TimerId) {
        let _one_at_a_time = self.arming.lock().await;
        match self.store.one(id).await {
            Ok(kept) => {
                let at = kept.and_then(|kept| kept.timer.alarm());
                self.alarms.set(id, at);
            }
            Err(problem) => {
                tracing::warn!(?problem, "a timer's end is read again");
                self.later(id);
            }
        }
    }

    fn later(&self, id: &TimerId) {
        let wait = u64::try_from(ASK_AGAIN.as_millis()).unwrap_or(u64::MAX);
        self.alarms
            .set(id, Some(self.alarms.now().saturating_add(wait)));
    }

    fn told(&self, chat: &str) {
        self.changes
            .send_modify(|count| *count = count.wrapping_add(1));
        if let Some(told) = self.chat_changed.get() {
            told(chat);
        }
    }
}
