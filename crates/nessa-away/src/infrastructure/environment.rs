use super::AwayProvider;
use crate::{
    application::{Ask, Aways, ChatRecords, Place},
    domain::{ChatRecord, Placed},
};
use nessa_agent_domain::agent_execution::leases::{
    EnvironmentRef, LeaseCleanup, LeaseEndCause, LeaseId, LeaseRefusal, LeaseTerms, LeaseWork,
    SandboxProfiles,
};
use nessa_agent_ports::agent_execution::{agents::AgentError, providers::AgentProvider};
use nessa_conversation::application::{
    AskForPlace, ConversationError, Environment, EnvironmentDeclaration, EnvironmentFuture,
    EnvironmentLease, GrantedTerms, LeaseHold, LeaseRelease, LeaseScope, OtherMachines,
    PlaceRefused, PlacedThread,
};
use nessa_conversation_core::ConversationId;
use std::{path::PathBuf, sync::Arc};

pub struct AwayThreads {
    aways: Arc<Aways>,
    chats: Arc<dyn ChatRecords>,
}

impl AwayThreads {
    pub fn new(aways: Arc<Aways>, chats: Arc<dyn ChatRecords>) -> Self {
        Self { aways, chats }
    }

    fn read(
        &self,
        thread: &ConversationId,
        whose: impl FnOnce(Option<ChatRecord>) -> bool,
    ) -> Result<Option<Placed>, ConversationError> {
        let id = thread.to_string();
        let read = || {
            if !whose(self.chats.read(&id)?) {
                return Ok(None);
            }
            self.aways.placed(&id)
        };
        read().map_err(|error| {
            tracing::warn!(%error, %thread, "a thread's place can't be read");
            ConversationError::PlacementUnreadable
        })
    }

    fn placed_here(&self, thread: &ConversationId) -> Result<Option<Placed>, ConversationError> {
        self.read(thread, |chat| chat.is_none())
    }
}

fn told(placed: Placed) -> PlacedThread {
    PlacedThread {
        machine: placed.machine,
        branch: placed.branch,
        folder: placed.folder,
    }
}

impl OtherMachines for AwayThreads {
    fn admit(&self, ask: AskForPlace) -> EnvironmentFuture<'_, Result<PlacedThread, PlaceRefused>> {
        Box::pin(async move {
            let place = match ask.place.as_str() {
                "new" => Place::New,
                machine => Place::Machine(machine.to_owned()),
            };
            self.aways
                .admit(Ask {
                    thread: ask.thread.to_string(),
                    place,
                    folder: ask.folder,
                    agent: ask.agent,
                    who: ask.initiator,
                })
                .await
                .map(told)
                .map_err(|error| PlaceRefused(error.to_string()))
        })
    }

    fn withdraw<'a>(&'a self, thread: &'a ConversationId) -> EnvironmentFuture<'a, ()> {
        Box::pin(async move {
            if let Err(error) = self.aways.withdraw(&thread.to_string()).await {
                tracing::warn!(%error, %thread, "the place of a thread that was not made stays for now");
            }
        })
    }

    fn placed(&self, thread: &ConversationId) -> Result<Option<PlacedThread>, ConversationError> {
        Ok(self.placed_here(thread)?.map(told))
    }

    fn own_folder(&self, chat: &ConversationId) -> Result<Option<PathBuf>, ConversationError> {
        Ok(self
            .read(chat, |chat| chat.is_some_and(|chat| chat.has_left_before()))?
            .map(|placed| placed.folder))
    }

    fn environment(
        &self,
        thread: &ConversationId,
    ) -> Result<Option<Arc<dyn Environment>>, ConversationError> {
        Ok(self.placed_here(thread)?.map(|placed| {
            Arc::new(AwayEnvironment {
                folder: placed.folder.display().to_string(),
                aways: self.aways.clone(),
                thread: thread.to_string(),
            }) as Arc<dyn Environment>
        }))
    }
}

struct AwayEnvironment {
    folder: String,
    aways: Arc<Aways>,
    thread: String,
}

impl Environment for AwayEnvironment {
    fn declaration(&self) -> EnvironmentDeclaration {
        EnvironmentDeclaration {
            environment: EnvironmentRef::Here,
            sandbox: SandboxProfiles::HARNESS_DEFAULT,
            lease_scope: LeaseScope::Conversation,
        }
    }

    fn open<'a>(
        &'a self,
        _lease: &'a LeaseId,
        grant: &'a LeaseTerms,
        binding: Arc<dyn AgentProvider>,
    ) -> EnvironmentFuture<'a, Result<EnvironmentLease, LeaseRefusal>> {
        Box::pin(async move {
            let LeaseWork::Agent(work) = &grant.work;
            let hold = AwayHold {
                aways: self.aways.clone(),
                thread: self.thread.clone(),
                agent: work.agent().to_owned(),
            };
            Ok(EnvironmentLease {
                provider: hold.provider(binding),
                hold: Arc::new(hold),
                granted: GrantedTerms {
                    sandbox: grant.sandbox,
                    timeout_ms: None,
                    lease_ms: None,
                },
                workspace: Some(self.folder.clone()),
            })
        })
    }

    fn account<'a>(&'a self, _lease: &'a LeaseId) -> EnvironmentFuture<'a, Option<LeaseCleanup>> {
        Box::pin(async { Some(LeaseCleanup::NotHeld) })
    }
}

struct AwayHold {
    aways: Arc<Aways>,
    thread: String,
    agent: String,
}

impl AwayHold {
    fn provider(&self, binding: Arc<dyn AgentProvider>) -> Arc<dyn AgentProvider> {
        Arc::new(AwayProvider::new(
            binding,
            self.aways.clone(),
            self.thread.clone(),
            self.agent.clone(),
        ))
    }
}

impl LeaseHold for AwayHold {
    fn model_provider(
        &self,
        binding: Arc<dyn AgentProvider>,
    ) -> Result<Arc<dyn AgentProvider>, AgentError> {
        Ok(self.provider(binding))
    }

    fn ends(&self) -> Option<EnvironmentFuture<'static, LeaseEndCause>> {
        None
    }

    fn end(&self, _cause: LeaseEndCause) -> EnvironmentFuture<'_, LeaseRelease> {
        Box::pin(async { LeaseRelease::ByAgentClose })
    }
}
