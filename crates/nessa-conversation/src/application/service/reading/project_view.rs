use super::super::publishing::publish_file::unix_ms;
use super::super::{load_conversation, ConversationService};
use crate::application::access_policy::{
    AccessAction, AccessAsk, AccessDecision, AccessDenial, AccessResource, AccessSubject,
    RequestShape,
};
use crate::application::{
    AgentToolSource, ConversationCaller, ConversationError, ListedConversation, Reader,
};
use crate::domain::{Channel, ChannelId, Conversation};
use nessa_conversation_core::ConversationId;
use nessa_projection_core::chat_state::{ChatFacts, ChatState};
use nessa_session_view::view::ListedPlan;
use std::cmp::Reverse;
use std::collections::HashSet;

pub const MAX_PROJECT_THREADS: usize = 50;

#[derive(Clone, Copy, Debug)]
pub struct ProjectThreadsAsked {
    pub state: Option<ChatState>,
    pub archived: bool,
    pub limit: usize,
}

#[derive(Clone, Debug)]
pub struct ProjectThread {
    pub id: ConversationId,
    pub title: Option<String>,
    pub state: ChatState,
    pub preview: Option<String>,
    pub updated_at_ms: u64,
    pub running_since_ms: Option<u64>,
    pub plan: Option<ListedPlan>,
    pub questions: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct ProjectThreads {
    pub project: ProjectOf,
    pub threads: Vec<ProjectThread>,
    pub left_out: usize,
    pub now_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectOf {
    pub id: String,
    pub name: String,
    pub lead: Option<ConversationId>,
}

impl From<&Channel> for ProjectOf {
    fn from(channel: &Channel) -> Self {
        Self {
            id: channel.id().as_str().to_owned(),
            name: channel.name().as_str().to_owned(),
            lead: channel.lead(),
        }
    }
}

pub(in crate::application::service) struct ProjectFacts {
    lead: Option<String>,
    record: Option<Conversation>,
}

fn asking<'a>(
    source: &'a AgentToolSource,
    caller: &'a ConversationCaller,
    conversation: &'a str,
) -> AccessSubject<'a> {
    AccessSubject::AgentTurn {
        organization: &caller.organization_id,
        principal: source.asked_of(),
        owner_initiated: source.owner_initiated(),
        conversation,
        is_helper: false,
    }
}

impl ConversationService {
    pub async fn project_told(
        &self,
        chat: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<Option<ProjectOf>, ConversationError> {
        let Some(project) = self.project_of(chat).await? else {
            return Ok(None);
        };
        Ok(self
            .admits_project_read(caller, &project.id)
            .await?
            .then_some(project))
    }

    pub async fn check_project_read(
        &self,
        source: &AgentToolSource,
        chat: &ConversationId,
    ) -> Result<(), ConversationError> {
        let conversation = source.conversation().to_string();
        let caller = source.caller();
        match self
            .project_read(asking(source, &caller, &conversation), chat)
            .await?
        {
            AccessDecision::Allow { .. } => Ok(()),
            AccessDecision::Deny(AccessDenial::Unavailable) => Err(ConversationError::Unavailable),
            AccessDecision::Deny(_) => Err(ConversationError::NotFound),
        }
    }

    async fn project_of(
        &self,
        chat: &ConversationId,
    ) -> Result<Option<ProjectOf>, ConversationError> {
        let Some(store) = self.channel_store() else {
            return Ok(None);
        };
        let Some(id) = store.channel_of(chat).await? else {
            return Ok(None);
        };
        Ok(store.get(&id).await?.as_ref().map(ProjectOf::from))
    }

    pub(in crate::application::service) async fn project_read(
        &self,
        subject: AccessSubject<'_>,
        chat: &ConversationId,
    ) -> Result<AccessDecision, ConversationError> {
        let facts = self.project_facts(chat).await?;
        Ok(self.decide_project_read(subject, &facts))
    }

    pub(in crate::application::service) async fn project_facts(
        &self,
        chat: &ConversationId,
    ) -> Result<ProjectFacts, ConversationError> {
        let lead = self
            .project_of(chat)
            .await?
            .and_then(|project| project.lead)
            .map(|lead| lead.to_string());
        Ok(ProjectFacts {
            lead,
            record: load_conversation(self.inner.metadata.as_ref(), chat).await?,
        })
    }

    pub(in crate::application::service) fn decide_project_read(
        &self,
        subject: AccessSubject<'_>,
        facts: &ProjectFacts,
    ) -> AccessDecision {
        let Some(record) = &facts.record else {
            return AccessDecision::Deny(AccessDenial::NotPermitted);
        };
        self.inner.access_policy.evaluate(&AccessAsk {
            subject,
            action: AccessAction::ReadProject,
            resource: AccessResource::in_project_of(record, facts.lead.as_deref()),
            held: None,
            request: RequestShape::default(),
            target: None,
        })
    }

    pub async fn project_threads(
        &self,
        source: &AgentToolSource,
        asked: ProjectThreadsAsked,
    ) -> Result<ProjectThreads, ConversationError> {
        if !(1..=MAX_PROJECT_THREADS).contains(&asked.limit) {
            return Err(ConversationError::InvalidInput);
        }
        let _admission = self.admit().await?;
        let (_, ids) = self.led_project(source).await?;
        let listing = &self.inner.listing;
        let mut listed = listing.listed(&ids, false, &Reader::Owner).await?;
        if asked.archived || asked.state == Some(ChatState::Archived) {
            let archived = listing.listed(&ids, true, &Reader::Owner).await?;
            let now: HashSet<_> = archived.iter().map(|row| row.conversation.id()).collect();
            listed.retain(|row| !now.contains(row.conversation.id()));
            listed.extend(archived);
        }
        let turns = self.running_ids(&listed).await;
        let (project, ids) = self.led_project(source).await?;
        let ids: HashSet<_> = ids.into_iter().collect();
        listed.retain(|row| ids.contains(row.conversation.id()));
        let listed = self.readable_in_project(source, &project, listed)?;
        let caller = source.caller();
        let asks_for = self.asks_for_list(&caller);
        let entries = super::super::list_entries(
            &listed,
            &turns,
            &std::collections::HashMap::new(),
            &Reader::Owner,
            &asks_for,
        );
        let mut threads: Vec<ProjectThread> = listed
            .iter()
            .zip(entries)
            .map(|(row, entry)| {
                let id = row.conversation.id();
                let review_open = turns.get(id).is_some_and(|turn| {
                    turn.reviewed && asks_for(&row.conversation, turn.initiator.as_deref())
                });
                let shown = entry.ask.filter(|ask| !ask.is_screening());
                let questions: Vec<String> = shown
                    .map(|ask| ask.question)
                    .into_iter()
                    .chain(entry.questions.into_iter().map(|each| each.message))
                    .collect();
                ProjectThread {
                    id: id.clone(),
                    title: entry.title,
                    state: ChatFacts {
                        question_open: !questions.is_empty(),
                        review_open,
                        running: entry.running,
                        archived: entry.archived,
                    }
                    .state(),
                    preview: entry.preview,
                    updated_at_ms: entry.updated_at_ms,
                    running_since_ms: entry.running_since_ms,
                    plan: entry.plan,
                    questions,
                }
            })
            .filter(|thread| asked.state.is_none_or(|state| thread.state == state))
            .collect();
        threads.sort_by_cached_key(|thread| {
            (
                thread.state,
                Reverse(thread.updated_at_ms),
                thread.id.to_string(),
            )
        });
        let left_out = threads.len().saturating_sub(asked.limit);
        threads.truncate(asked.limit);
        Ok(ProjectThreads {
            project,
            threads,
            left_out,
            now_ms: unix_ms(nessa_timer::clock::wall_now()),
        })
    }

    async fn led_project(
        &self,
        source: &AgentToolSource,
    ) -> Result<(ProjectOf, Vec<ConversationId>), ConversationError> {
        let project = self
            .project_of(source.conversation())
            .await?
            .filter(|project| project.lead.as_ref() == Some(source.conversation()))
            .ok_or(ConversationError::NotFound)?;
        let store = self.channel_store().ok_or(ConversationError::Unavailable)?;
        let channel = ChannelId::new(&project.id).map_err(|_| ConversationError::Metadata)?;
        let ids = store.conversations_in(&channel).await?;
        Ok((project, ids))
    }

    fn readable_in_project(
        &self,
        source: &AgentToolSource,
        project: &ProjectOf,
        listed: Vec<ListedConversation>,
    ) -> Result<Vec<ListedConversation>, ConversationError> {
        let lead = project.lead.as_ref().map(ToString::to_string);
        let conversation = source.conversation().to_string();
        let caller = source.caller();
        let mut readable = Vec::with_capacity(listed.len());
        for row in listed {
            match self.inner.access_policy.evaluate(&AccessAsk {
                subject: asking(source, &caller, &conversation),
                action: AccessAction::ReadProject,
                resource: AccessResource::in_project_of(&row.conversation, lead.as_deref()),
                held: None,
                request: RequestShape::default(),
                target: None,
            }) {
                AccessDecision::Allow { .. } => readable.push(row),
                AccessDecision::Deny(AccessDenial::Unavailable) => {
                    return Err(ConversationError::Unavailable)
                }
                AccessDecision::Deny(_) => {}
            }
        }
        Ok(readable)
    }
}
