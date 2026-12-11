use super::{ConversationError, ConversationFuture};
use crate::domain::ProviderSessionErasure;
use futures_util::future::join_all;
use nessa_protocol::agents::AgentId;
use nessa_sdk::domain::agent_execution::sessions::ExecutionSessionId;
use std::{
    collections::HashMap,
    future::Future,
    pin::Pin,
    sync::{Arc, Mutex, PoisonError},
};

/// Asks one agent to delete its own record of a provider session nothing runs
/// any more, and says what that settled.
///
/// The port a conversation's deletion reaches an agent's store through. What
/// an answer means is the agent's binding's to say, so an implementation
/// reports it as that binding reports it and claims nothing more: an agent
/// that archives is not reported as having erased.
///
/// # Errors
/// [`ConversationError::Agent`] with the typed reason the agent could not be
/// asked or refused; the deletion stays unfinished and is asked again.
pub trait ProviderSessionEraser: Send + Sync {
    fn erase(&self, session: ExecutionSessionId) -> ConversationFuture<'_, ProviderSessionErasure>;
    /// As [`Self::erase`], for a session an agent kept while it worked in a
    /// channel's folder, `place`: an agent that keys its sessions by the
    /// folder it worked in is asked from there. The default asks as
    /// [`Self::erase`] does, which is right for an eraser whose agent keeps
    /// its sessions in one place whatever folder it worked in.
    fn erase_in(
        &self,
        session: ExecutionSessionId,
        place: super::AgentPlace,
    ) -> ConversationFuture<'_, ProviderSessionErasure> {
        let _ = place;
        self.erase(session)
    }
    /// Resolves once every ask this eraser started, and whose caller stopped
    /// waiting, has finished cleaning up after itself — within the eraser's
    /// own bound. Awaited by retirement before the runtime ends. The default
    /// has nothing outstanding.
    fn settled(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(async {})
    }
    /// Whether an ask this eraser started may still hold a process or what its
    /// launch made, past [`Self::settled`]'s bound too. No default: an eraser
    /// that launches nothing answers `false` itself, so none can claim it by
    /// omission (ADR 221).
    fn cleanup_outstanding(&self) -> bool;
}

/// Every agent's [`ProviderSessionEraser`], keyed by agent: the one authority
/// a deletion asks about the agent's own record, and which decides who is
/// asked. Composition registers one per agent it builds at start, and one
/// maker for the agents it can only decide on when asked, such as a catalog
/// agent enabled later; nothing else names an agent here.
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
    /// Make `eraser` the one asked for conversations on `agent`, in place of
    /// any registered before it.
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
    /// Whether an eraser is registered for `agent`.
    #[cfg(all(any(test, feature = "test-support"), unix))]
    pub fn handles(&self, agent: AgentId) -> bool {
        self.erasers.contains_key(&agent)
    }
    /// Until every registered eraser has settled what it started.
    pub async fn settled(&self) {
        let every = self.every();
        join_all(every.iter().map(|eraser| eraser.settled())).await;
    }
    /// Whether any registered eraser still has a deletion process to stop.
    pub fn cleanup_outstanding(&self) -> bool {
        self.every()
            .iter()
            .any(|eraser| eraser.cleanup_outstanding())
    }
    /// Who is asked about a session of a conversation on `agent`: the
    /// decision, taken before anybody is asked, so a caller that has to spend
    /// something to ask — an agent launch — spends it only when somebody will
    /// be.
    ///
    /// `agent` is `None` for a conversation naming an agent this build has no
    /// adapter for, which is answered [`ProviderSessionHandler::NoHandler`].
    ///
    /// # Errors
    /// [`ConversationError::AgentNotConfigured`] for an agent not built this
    /// run that the maker does not take either.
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

/// Who [`ProviderSessionErasers::handler`] says is asked.
pub enum ProviderSessionHandler {
    /// Nobody can ask this conversation's agent, ever: record
    /// [`ProviderSessionErasure::NoHandler`].
    NoHandler,
    /// Ask this eraser.
    Ask(Arc<dyn ProviderSessionEraser>),
}
