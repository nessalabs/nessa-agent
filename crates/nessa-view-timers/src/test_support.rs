use std::{collections::BTreeMap, sync::Mutex};

use async_trait::async_trait;
use tokio::sync::Notify;

use crate::application::{Alarms, TimerId};

#[derive(Default)]
pub struct HandClock {
    now: Mutex<u64>,
    set: Mutex<BTreeMap<(u64, String, String), ()>>,
    moved: Notify,
}

impl HandClock {
    pub fn at(&self, now: u64) {
        *self.now.lock().unwrap() = now;
        self.moved.notify_one();
    }

    pub fn armed(&self) -> Vec<u64> {
        let set = self.set.lock().unwrap();
        set.keys().map(|(at, _, _)| *at).collect()
    }
}

#[async_trait]
impl Alarms for HandClock {
    fn now(&self) -> u64 {
        *self.now.lock().unwrap()
    }

    fn set(&self, id: &TimerId, at: Option<u64>) {
        let mut set = self.set.lock().unwrap();
        set.retain(|(_, chat, view), ()| (chat, view) != (&id.chat, &id.view));
        if let Some(at) = at {
            set.insert((at, id.chat.clone(), id.view.clone()), ());
        }
        self.moved.notify_one();
    }

    async fn due(&self) -> TimerId {
        loop {
            let next = self.set.lock().unwrap().keys().next().cloned();
            if let Some((at, chat, view)) = next.filter(|(at, _, _)| *at <= self.now()) {
                self.set
                    .lock()
                    .unwrap()
                    .remove(&(at, chat.clone(), view.clone()));
                return TimerId { chat, view };
            }
            self.moved.notified().await;
        }
    }
}
