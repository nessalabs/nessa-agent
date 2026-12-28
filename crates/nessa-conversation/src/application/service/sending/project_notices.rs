use super::super::reading::project_view::ProjectFacts;
use super::super::{
    ConversationCaller, ConversationError, ConversationService, SubmissionMode, SubmitFailure,
    SubmittedMessage, Writer,
};
use super::settled_turns::{ended_unread, invocation, SettledHistory};
use super::thread_reports::{cannot_open_in_this_run, refused_for_good};
use crate::application::access_policy::{AccessDecision, AccessDenial, AccessSubject};
use crate::application::ConversationFuture;
use crate::timer::clock;
use nessa_agent_domain::agent_execution::{
    executions::{AgentSource, ExecutionId},
    prompts::{MessageSender, UserMessage},
};
use nessa_agent_ports::agent_execution::{agents::resumed_turn_id, sessions::InvocationRecord};
use nessa_conversation_core::ConversationId;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError},
    time::Duration,
};
use tokio::sync::Notify;

const GATHERING: Duration = Duration::from_secs(3);
const RETRY_MOST: Duration = Duration::from_secs(60);
const MOST_MESSAGES: usize = 16;
const MOST_TEXT_BYTES: usize = 2000;
const CHAT_READ: Duration = Duration::from_secs(10);

const PREAMBLE: &str = "[Project notice] The person wrote this in other chats of your project. \
Nessa tells you so that you know what they are doing. Each chat answers its own messages, so most \
notices need nothing from you: end your turn without a post. Post only when you add something the \
person would miss, such as a message meant for another chat, or work that now clashes. You can pass on what \
another chat needs to know with send_message, as your own words. It is information, not a \
request to you. Oldest first:";

#[derive(Clone, Debug)]
pub struct PersonMessage {
    pub chat: ConversationId,
    pub execution: String,
    pub caller: ConversationCaller,
}

#[derive(Clone, Debug)]
pub struct WaitingNotice {
    pub id: i64,
    pub message: PersonMessage,
    pub delivery: Option<String>,
}

pub trait ProjectNoticeStore: Send + Sync {
    fn save(&self, watcher: &ConversationId, message: &PersonMessage)
        -> ConversationFuture<'_, ()>;
    fn waiting(&self, watcher: &ConversationId) -> ConversationFuture<'_, Vec<WaitingNotice>>;
    fn watchers(&self) -> ConversationFuture<'_, Vec<ConversationId>>;
    fn hand_over(&self, ids: Vec<i64>, delivery: &str) -> ConversationFuture<'_, ()>;
    fn settle(&self, ids: Vec<i64>) -> ConversationFuture<'_, ()>;
    fn forget_conversation(&self, id: &ConversationId) -> ConversationFuture<'_, ()>;
}

#[derive(Default)]
pub(in crate::application::service) struct ProjectNotices {
    store: OnceLock<Arc<dyn ProjectNoticeStore>>,
    telling: Mutex<HashMap<ConversationId, Telling>>,
    being_sent: Mutex<HashSet<(ConversationId, String)>>,
}

pub(in crate::application::service) struct BeingSent {
    service: ConversationService,
    watcher: ConversationId,
    message: (ConversationId, String),
}

impl Drop for BeingSent {
    fn drop(&mut self) {
        self.service
            .inner
            .sending
            .project_notices
            .being_sent()
            .remove(&self.message);
        if tokio::runtime::Handle::try_current().is_ok() {
            self.service.tell(self.watcher.clone());
        }
    }
}

#[derive(Default)]
struct Telling {
    again: bool,
    turn_ended: Arc<Notify>,
}

impl ProjectNotices {
    fn telling(&self) -> MutexGuard<'_, HashMap<ConversationId, Telling>> {
        self.telling.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn being_sent(&self) -> MutexGuard<'_, HashSet<(ConversationId, String)>> {
        self.being_sent
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn begin(&self, watcher: &ConversationId) -> Option<Arc<Notify>> {
        let mut telling = self.telling();
        if let Some(under_way) = telling.get_mut(watcher) {
            under_way.again = true;
            return None;
        }
        let begun = Telling::default();
        let turn_ended = begun.turn_ended.clone();
        telling.insert(watcher.clone(), begun);
        Some(turn_ended)
    }

    fn end(&self, watcher: &ConversationId) -> bool {
        let mut telling = self.telling();
        match telling.get_mut(watcher) {
            Some(under_way) if under_way.again => {
                under_way.again = false;
                false
            }
            _ => {
                telling.remove(watcher);
                true
            }
        }
    }

    pub(super) fn turn_ended(&self, conversation: &ConversationId) {
        if let Some(under_way) = self.telling().get(conversation) {
            under_way.turn_ended.notify_one();
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Told {
    Nothing,
    Handed,
    Later,
    NotInThisRun,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    thread_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<String>,
    turn_id: String,
    text: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    cut: bool,
    #[serde(skip_serializing_if = "is_zero")]
    attachments: usize,
}

fn is_zero(count: &usize) -> bool {
    *count == 0
}

impl Entry {
    fn of(chat: &ConversationId, turn: &str, title: Option<String>, said: &UserMessage) -> Self {
        let mut entry = Self {
            thread_id: chat.to_string(),
            title,
            turn_id: turn.to_owned(),
            text: said.text_str().to_owned(),
            cut: false,
            attachments: said.images().len() + said.files().len() + said.uploads().len(),
        };
        entry.keep(MOST_TEXT_BYTES);
        entry.fit(2 * MOST_TEXT_BYTES);
        entry
    }

    fn keep(&mut self, text_bytes: usize) {
        let mut end = self.text.len().min(text_bytes);
        while !self.text.is_char_boundary(end) {
            end -= 1;
        }
        self.cut |= end < self.text.len();
        self.text.truncate(end);
    }

    fn fit(&mut self, line_bytes: usize) {
        while !self.text.is_empty() && self.line().len() > line_bytes {
            self.keep(self.text.len() / 2);
        }
    }

    fn line(&self) -> String {
        serde_json::to_string(self).expect("strings serialize")
    }
}

enum Read {
    Said(Box<Entry>),
    NotTold,
    Unreadable,
}

#[derive(Default)]
struct Gathered<'a> {
    said: Vec<(&'a WaitingNotice, Entry)>,
    not_told: Vec<&'a WaitingNotice>,
    earlier: Vec<&'a WaitingNotice>,
    unreadable: bool,
}

impl<'a> Gathered<'a> {
    fn within(mut self, limit: usize) -> (String, Self) {
        let mut entries: Vec<String> = Vec::new();
        let mut length = PREAMBLE.len() + earlier_line(usize::MAX).len();
        let mut kept = Vec::new();
        let mut full = false;
        for (notice, mut entry) in self.said {
            if kept.is_empty() {
                entry.fit(limit.saturating_sub(length + 1));
            }
            let line = entry.line();
            length += 1 + line.len();
            full |= !kept.is_empty() && length > limit;
            if full {
                self.earlier.push(notice);
            } else {
                entries.push(line);
                kept.push((notice, entry));
            }
        }
        self.said = kept;
        let mut lines = vec![PREAMBLE.to_owned()];
        if !self.earlier.is_empty() {
            lines.push(earlier_line(self.earlier.len()));
        }
        lines.extend(entries.into_iter().rev());
        (lines.join("\n"), self)
    }
}

fn earlier_line(count: usize) -> String {
    format!("{{\"earlierMessagesLeftOut\":{count}}}")
}

pub(in crate::application::service) fn delivery_id(
    watcher: &ConversationId,
    chat: &str,
    execution: &str,
) -> String {
    let bytes =
        serde_json::to_vec(&(watcher.to_string(), chat, execution)).expect("strings serialize");
    format!("project-notice-{:x}", Sha256::digest(bytes))
}

pub(in crate::application::service) fn is_notice(
    watcher: &ConversationId,
    record: &InvocationRecord,
) -> bool {
    match record.request.user_message.sender() {
        MessageSender::Agent(source) => {
            delivery_id(watcher, source.conversation(), source.execution().as_str())
                == record.request.execution_id.as_str()
        }
        _ => false,
    }
}

pub(in crate::application::service) fn notice_turns(
    watcher: &ConversationId,
    history: &[InvocationRecord],
) -> Vec<ExecutionId> {
    history
        .iter()
        .filter(|record| is_notice(watcher, record))
        .map(|record| {
            let mut turn = record.request.execution_id.clone();
            while let Some(next) = resumed_turn_id(history, &turn) {
                turn = next;
            }
            turn
        })
        .collect()
}

fn ids<'a>(notices: impl IntoIterator<Item = &'a WaitingNotice>) -> Vec<i64> {
    notices.into_iter().map(|notice| notice.id).collect()
}

impl ConversationService {
    pub fn bind_project_notices(&self, store: Arc<dyn ProjectNoticeStore>) {
        assert!(
            self.inner.sending.project_notices.store.set(store).is_ok(),
            "project_notices.store wired once"
        );
    }

    fn project_notices(&self) -> Option<&Arc<dyn ProjectNoticeStore>> {
        self.inner.sending.project_notices.store.get()
    }

    pub(in crate::application::service) async fn person_writes(
        &self,
        message: PersonMessage,
    ) -> Option<BeingSent> {
        let store = self.project_notices()?;
        let facts = match self.project_facts(&message.chat).await {
            Ok(facts) => facts,
            Err(error) => {
                tracing::warn!(conversation_id = %message.chat, %error, "the lead was not told of a message: its project could not be read");
                return None;
            }
        };
        let watcher = facts
            .lead()
            .filter(|lead| **lead != message.chat)
            .cloned()?;
        if matches!(
            self.may_notice(&watcher, &message, &facts),
            AccessDecision::Deny(denial) if denial != AccessDenial::Unavailable
        ) {
            return None;
        }
        let notices = &self.inner.sending.project_notices;
        let sent = (message.chat.clone(), message.execution.clone());
        notices.being_sent().insert(sent.clone());
        let being_sent = BeingSent {
            service: self.clone(),
            watcher,
            message: sent,
        };
        if let Err(error) = store.save(&being_sent.watcher, &message).await {
            tracing::warn!(conversation_id = %message.chat, %error, "the lead was not told of a message: the notice could not be saved");
        }
        Some(being_sent)
    }

    pub async fn resume_project_notices(&self) -> Result<usize, ConversationError> {
        let Some(store) = self.project_notices() else {
            return Ok(0);
        };
        let watchers = store.watchers().await?;
        let found = watchers.len();
        for watcher in watchers {
            self.tell(watcher);
        }
        Ok(found)
    }

    pub(in crate::application::service) async fn forget_project_notices_of(
        &self,
        id: &ConversationId,
    ) {
        if let Some(store) = self.project_notices() {
            if let Err(error) = store.forget_conversation(id).await {
                tracing::warn!(conversation_id = %id, %error, "saved project notices of a deleted conversation were not let go");
            }
        }
    }

    fn tell(&self, watcher: ConversationId) {
        let Some(turn_ended) = self.inner.sending.project_notices.begin(&watcher) else {
            return;
        };
        let service = self.clone();
        self.spawn_task(async move { service.keep_telling(watcher, turn_ended).await });
    }

    async fn keep_telling(&self, watcher: ConversationId, turn_ended: Arc<Notify>) {
        let notices = &self.inner.sending.project_notices;
        let mut retired = self.inner.retired.subscribe();
        let mut delay = GATHERING;
        loop {
            tokio::select! {
                () = clock::sleep(delay) => {}
                () = turn_ended.notified() => delay = GATHERING,
                _ = retired.changed() => return,
            }
            if self.inner.retirement.get().is_some() {
                return;
            }
            match self.tell_once(&watcher).await {
                Told::Nothing if notices.end(&watcher) => return,
                Told::NotInThisRun => {
                    notices.telling().remove(&watcher);
                    return;
                }
                Told::Nothing | Told::Handed => delay = GATHERING,
                Told::Later => delay = (delay * 2).min(RETRY_MOST),
            }
        }
    }

    async fn tell_once(&self, watcher: &ConversationId) -> Told {
        match self.tell_waiting(watcher).await {
            Ok(told) => told,
            Err(error) => {
                tracing::warn!(%watcher, %error, "a project notice waits for its chat");
                Told::Later
            }
        }
    }

    async fn tell_waiting(&self, watcher: &ConversationId) -> Result<Told, ConversationError> {
        let store = self
            .project_notices()
            .ok_or(ConversationError::Unavailable)?;
        let saved = store.waiting(watcher).await?;
        let Some(caller) = saved.last().map(|last| last.message.caller.clone()) else {
            return Ok(Told::Nothing);
        };
        if self.works(watcher).await {
            return Ok(Told::Later);
        }
        let mut gathered = self.gather(watcher, &saved).await;
        let admission = Arc::new(self.thread_admission(watcher).await);
        let Some(history) = self.settled_history(watcher, &caller).await else {
            return Ok(Told::Later);
        };
        if !history.posts_only() || history.is_empty() {
            store.settle(ids(&saved)).await?;
            return Ok(Told::Nothing);
        }
        let told: HashSet<i64> = saved
            .iter()
            .filter(|notice| {
                notice
                    .delivery
                    .as_deref()
                    .is_some_and(|delivery| invocation(&history, delivery).is_some())
            })
            .map(|notice| notice.id)
            .collect();
        store.settle(told.iter().copied().collect()).await?;
        gathered
            .said
            .retain(|(notice, _)| !told.contains(&notice.id));
        gathered.earlier.retain(|notice| !told.contains(&notice.id));
        if self.works(watcher).await
            || self.reports_paused(watcher, &caller, &history).await?
            || self.awaits_continuation(watcher).await
        {
            return Ok(Told::Later);
        }
        let mut readable = Vec::new();
        for (notice, entry) in std::mem::take(&mut gathered.said) {
            let facts = self.project_facts(&notice.message.chat).await?;
            match self.may_notice(watcher, &notice.message, &facts) {
                AccessDecision::Allow { .. } => readable.push((notice, entry)),
                AccessDecision::Deny(AccessDenial::Unavailable) => gathered.unreadable = true,
                AccessDecision::Deny(_) => gathered.not_told.push(notice),
            }
        }
        gathered.said = readable;
        let (text, gathered) = gathered.within(self.inner.limits.max_input_bytes);
        store.settle(ids(gathered.not_told)).await?;
        let Some((last, _)) = gathered.said.first() else {
            return Ok(if gathered.unreadable || !gathered.earlier.is_empty() {
                Told::Later
            } else {
                Told::Nothing
            });
        };
        let source = ExecutionId::new(last.message.execution.clone())
            .and_then(|execution| AgentSource::new(last.message.chat.to_string(), execution))
            .map_err(|_| ConversationError::InvalidInput)?;
        let delivery = delivery_id(
            watcher,
            &last.message.chat.to_string(),
            &last.message.execution,
        );
        let caller = ConversationCaller {
            action_id: delivery.clone(),
            ..last.message.caller.clone()
        };
        let mut handed = ids(gathered.earlier);
        handed.extend(gathered.said.iter().map(|(notice, _)| notice.id));
        store.hand_over(handed.clone(), &delivery).await?;
        let answer = self
            .submit_as(
                watcher.clone(),
                caller,
                delivery,
                SubmittedMessage {
                    text,
                    ..SubmittedMessage::default()
                },
                SubmissionMode::Queue,
                Writer::Relayed {
                    source,
                    _admission: admission,
                },
            )
            .await
            .map_err(SubmitFailure::into_error);
        match answer {
            Ok(_) => {
                store.settle(handed).await?;
                Ok(Told::Handed)
            }
            Err(error) if refused_for_good(&error) => {
                tracing::warn!(%watcher, %error, "a project notice was refused by its chat; it is let go");
                store.settle(handed).await?;
                Ok(Told::Handed)
            }
            Err(error) if cannot_open_in_this_run(&error) => {
                tracing::warn!(%watcher, %error, "a chat cannot open in this run; its project notices stay saved for the next start");
                Ok(Told::NotInThisRun)
            }
            Err(error) => Err(error),
        }
    }

    async fn works(&self, id: &ConversationId) -> bool {
        self.live(id)
            .await
            .is_some_and(|live| !live.agent.state().unfinished().is_empty())
    }

    async fn gather<'a>(
        &self,
        watcher: &ConversationId,
        saved: &'a [WaitingNotice],
    ) -> Gathered<'a> {
        let being_sent = self.inner.sending.project_notices.being_sent().clone();
        let mut gathered = Gathered::default();
        let mut chats: HashMap<&ConversationId, Option<SettledHistory>> = HashMap::new();
        for notice in saved.iter().rev() {
            let message = &notice.message;
            if being_sent.contains(&(message.chat.clone(), message.execution.clone())) {
                gathered.unreadable = true;
                continue;
            }
            let read = match self.project_facts(&message.chat).await {
                Ok(facts) => match self.may_notice(watcher, message, &facts) {
                    AccessDecision::Allow { .. } if gathered.said.len() == MOST_MESSAGES => {
                        gathered.earlier.push(notice);
                        continue;
                    }
                    AccessDecision::Allow { .. } => {
                        if !chats.contains_key(&message.chat) {
                            let history = clock::timeout(
                                CHAT_READ,
                                self.settled_history(&message.chat, &message.caller),
                            )
                            .await
                            .unwrap_or_default();
                            chats.insert(&message.chat, history);
                        }
                        match chats.get(&message.chat).and_then(Option::as_ref) {
                            Some(history) => self.read_noticed(message, history).await,
                            None => Read::Unreadable,
                        }
                    }
                    AccessDecision::Deny(AccessDenial::Unavailable) => Read::Unreadable,
                    AccessDecision::Deny(_) => Read::NotTold,
                },
                Err(_) => Read::Unreadable,
            };
            match read {
                Read::Said(entry) => gathered.said.push((notice, *entry)),
                Read::NotTold => gathered.not_told.push(notice),
                Read::Unreadable => gathered.unreadable = true,
            }
        }
        gathered
    }

    async fn read_noticed(&self, message: &PersonMessage, history: &SettledHistory) -> Read {
        let Some(record) = invocation(history, &message.execution) else {
            return Read::NotTold;
        };
        if ended_unread(history, &message.execution) {
            return Read::NotTold;
        }
        let title = match self.inner.summaries.load(&message.chat).await {
            Ok(summary) => summary
                .as_ref()
                .and_then(|summary| summary.title())
                .map(|title| title.as_str().to_owned()),
            Err(_) => None,
        };
        Read::Said(Box::new(Entry::of(
            &message.chat,
            &message.execution,
            title,
            &record.request.user_message,
        )))
    }

    fn may_notice(
        &self,
        watcher: &ConversationId,
        message: &PersonMessage,
        facts: &ProjectFacts,
    ) -> AccessDecision {
        self.decide_project_read(
            AccessSubject::AgentTurn {
                organization: &message.caller.organization_id,
                principal: &message.caller.principal_id,
                owner_initiated: false,
                conversation: &watcher.to_string(),
                is_helper: false,
            },
            facts,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_agent_domain::agent_execution::prompts::PromptText;
    use nessa_auth_ports::{domain::OrganizationId, domain::PrincipalId};

    #[test]
    fn a_long_message_is_cut_to_its_share_and_says_so() {
        let chat = ConversationId::new("00000000-0000-4000-8000-000000000001").unwrap();
        let entry = |text: &str| {
            Entry::of(
                &chat,
                "turn",
                None,
                &UserMessage::text_only(PromptText::new(text).unwrap()),
            )
        };
        let short = entry("ship it");
        assert_eq!((short.text.as_str(), short.cut), ("ship it", false));
        assert!(!short.line().contains("cut"));
        for long in ["é".repeat(4000), "\u{1}".repeat(8000), "a".repeat(8192)] {
            let cut = entry(&long);
            assert!(cut.cut && long.starts_with(&cut.text) && !cut.text.is_empty());
            assert!(cut.line().len() <= 2 * MOST_TEXT_BYTES);
            assert!(PREAMBLE.len() + 1 + cut.line().len() <= 8192);
        }
    }

    #[test]
    fn a_notice_keeps_the_newest_that_fit_and_counts_the_rest() {
        let chat = ConversationId::new("00000000-0000-4000-8000-000000000001").unwrap();
        let saved: Vec<_> = (0..20)
            .map(|id| WaitingNotice {
                id,
                message: PersonMessage {
                    chat: chat.clone(),
                    execution: format!("turn {id}"),
                    caller: ConversationCaller {
                        organization_id: OrganizationId::new("home").unwrap(),
                        principal_id: PrincipalId::new("person").unwrap(),
                        surface_id: "desktop".into(),
                        action_id: format!("turn {id}"),
                        person: None,
                    },
                },
                delivery: None,
            })
            .collect();
        let gathered = |text: &str| {
            let said = UserMessage::text_only(PromptText::new(text).unwrap());
            let (earlier, newest) = saved.split_at(saved.len() - MOST_MESSAGES);
            Gathered {
                said: newest
                    .iter()
                    .rev()
                    .map(|notice| {
                        let turn = &notice.message.execution;
                        (notice, Entry::of(&chat, turn, None, &said))
                    })
                    .collect(),
                earlier: earlier.iter().rev().collect(),
                ..Gathered::default()
            }
        };
        let (text, short) = gathered("ship it").within(8192);
        assert_eq!(
            ids(short.said.iter().map(|(notice, _)| *notice)),
            (4..20).rev().collect::<Vec<_>>()
        );
        let lines: Vec<_> = text.lines().collect();
        assert_eq!(lines[1], earlier_line(4));
        assert!(lines[2].contains("turn 4") && lines[17].contains("turn 19"));

        let (text, long) = gathered(&"a".repeat(3000)).within(8192);
        assert!(text.len() <= 8192);
        assert_eq!(long.said.len() + long.earlier.len(), 20);
        assert_eq!(
            text.lines().nth(1),
            Some(&*earlier_line(long.earlier.len()))
        );
        assert_eq!(long.said[0].0.id, 19);
        assert!(long.said.len() > 1);

        let (text, one) = gathered(&"a".repeat(1000)).within(1024);
        assert!(text.len() <= 1024);
        assert_eq!(one.said.len(), 1);
        assert!(one.said[0].1.cut && !one.said[0].1.text.is_empty());
    }
}
