use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use tokio::sync::Mutex;

use crate::terminal::TerminalHub;

const ADMITTED_WORK_MAY_TAKE: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChatWork {
    pub running: usize,
    pub commands: usize,
    pub app_calls: usize,
}

#[async_trait]
pub trait RunningChats: Send + Sync {
    async fn work(&self) -> ChatWork;
    async fn close_if_idle(&self, wait: Duration) -> bool;
    fn reopen(&self);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct OpenWork {
    pub(super) chats: ChatWork,
    pub(super) terminals: usize,
}

impl OpenWork {
    pub(super) fn busy(self) -> bool {
        self.chats != ChatWork::default() || self.terminals > 0
    }
}

pub(super) struct GatewayWork {
    chats: Arc<dyn RunningChats>,
    terminals: Arc<TerminalHub>,
    one_at_a_time: Mutex<()>,
}

impl GatewayWork {
    pub(super) fn new(chats: Arc<dyn RunningChats>, terminals: Arc<TerminalHub>) -> Self {
        Self {
            chats,
            terminals,
            one_at_a_time: Mutex::default(),
        }
    }

    pub(super) async fn open(&self) -> OpenWork {
        OpenWork {
            chats: self.chats.work().await,
            terminals: self.terminals.open_count(),
        }
    }

    pub(super) async fn close_if_idle(&self) -> bool {
        let _turn = self.one_at_a_time.lock().await;
        if !self.chats.close_if_idle(ADMITTED_WORK_MAY_TAKE).await {
            return false;
        }
        let closed = self.terminals.close_if_idle();
        if !closed {
            self.chats.reopen();
        }
        closed
    }

    pub(super) async fn reopen(&self) {
        let _turn = self.one_at_a_time.lock().await;
        self.terminals.reopen();
        self.chats.reopen();
    }
}
