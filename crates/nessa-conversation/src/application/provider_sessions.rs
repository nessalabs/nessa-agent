use super::{ConversationError, ConversationFuture};
use crate::domain::ProviderSessionErasure;
use futures_util::future::join_all;
use nessa_agent_domain::agent_execution::sessions::ExecutionSessionId;
use nessa_types::agents::AgentId;
use std::{
    collections::HashMap,
    future::Future,
    pin::Pin,
    sync::{Arc, Mutex, PoisonError},
};

pub trait ProviderSessionEraser: Send + Sync {
    fn erase(&self, session: ExecutionSessionId) -> ConversationFuture<'_, ProviderSessionErasure>;
    fn erase_in(
        &self,
        session: ExecutionSessionId,
        place: super::AgentPlace,
    ) -> ConversationFuture<'_, ProviderSessionErasure> {
        let _ = place;
        self.erase(session)
    }
    fn settled(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(async {})
    }
    fn cleanup_outstanding(&self) -> bool;
}

#[derive(Clone, Default)]
pub struct ProviderSessionErasers {
    erasers: HashMap<AgentId, Arc<dyn ProviderSessionEraser>>,
    others: Option<OtherErasers>,
}

type MakeEraser = dyn Fn(AgentId) -> Option<Arc<dyn ProviderSessionEraser>> + Send + Sync;

#[derive(Clone)]
struct OtherErasers {
    make: Arc<MakeEraser>,
    made: Arc<Mutex<HashMap<AgentId, Arc<dyn ProviderSessionEraser>>>>,
}

impl OtherErasers {
    fn of(&self, agent: AgentId) -> Option<Arc<dyn ProviderSessionEraser>> {
        let mut made = self.made.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(eraser) = made.get(&agent) {
            return Some(eraser.clone());
        }
        let eraser = (self.make)(agent)?;
        made.insert(agent, eraser.clone());
        Some(eraser)
    }

    fn made(&self) -> Vec<Arc<dyn ProviderSessionEraser>> {
        self.made
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .values()
            .cloned()
            .collect()
    }
}

impl ProviderSessionErasers {
    pub fn register(&mut self, agent: AgentId, eraser: Arc<dyn ProviderSessionEraser>) {
        self.erasers.insert(agent, eraser);
    }
    pub fn register_others(
        &mut self,
        make: impl Fn(AgentId) -> Option<Arc<dyn ProviderSessionEraser>> + Send + Sync + 'static,
    ) {
        self.others = Some(OtherErasers {
            make: Arc::new(make),
            made: Arc::default(),
        });
    }
    fn every(&self) -> Vec<Arc<dyn ProviderSessionEraser>> {
        let mut every: Vec<_> = self.erasers.values().cloned().collect();
        if let Some(others) = &self.others {
            every.extend(others.made());
        }
        every
    }
    #[cfg(all(any(test, feature = "test-support"), unix))]
    pub fn handles(&self, agent: AgentId) -> bool {
        self.erasers.contains_key(&agent)
    }
    pub async fn settled(&self) {
        let every = self.every();
        join_all(every.iter().map(|eraser| eraser.settled())).await;
    }
    pub fn cleanup_outstanding(&self) -> bool {
        self.every()
            .iter()
            .any(|eraser| eraser.cleanup_outstanding())
    }
    pub fn handler(
        &self,
        agent: Option<AgentId>,
    ) -> Result<ProviderSessionHandler, ConversationError> {
        let Some(agent) = agent else {
            return Ok(ProviderSessionHandler::NoHandler);
        };
        if let Some(eraser) = self.erasers.get(&agent) {
            return Ok(ProviderSessionHandler::Ask(eraser.clone()));
        }
        self.others
            .as_ref()
            .and_then(|others| others.of(agent))
            .map(ProviderSessionHandler::Ask)
            .ok_or(ConversationError::AgentNotConfigured)
    }
}

pub enum ProviderSessionHandler {
    NoHandler,
    Ask(Arc<dyn ProviderSessionEraser>),
}
