//! A conversation that shows only what its agent posts: what its view keeps
//! of each turn. What a turn shows is decided in one place,
//! [`PostedTurn::shows`], from the history; here the view's messages are cut
//! to it, so every reader of a view gets the same chat and draws it as any
//! other. The transcript an agent or a person reads whole
//! ([`crate::transcript`]) is not cut.
//!
//! ```text
//! SessionSnapshot::posts ──PostedTurns::of──▶ facts per turn ──cut──▶ ConversationMessage::parts
//! ```
use super::projection::{hidden_input, injected_place};
use nessa_agent_domain::agent_execution::prompts::{MessageSender, UserMessage};
use nessa_agent_ports::agent_execution::sessions::{PostRecord, SessionSnapshot};
use nessa_projection_core::posts::{PostedTurn, TurnShows};
use nessa_session_view::view::{
    ConversationMessage, ConversationMessageStatus, ConversationPart, ConversationPending,
    ConversationView,
};
use std::collections::HashMap;

/// What the history of a conversation that shows only posts says of its
/// turns, by execution id.
#[derive(Clone, Debug, Default)]
pub(crate) struct PostedTurns(HashMap<String, TurnFacts>);

#[derive(Clone, Debug, Default)]
struct TurnFacts {
    by_person: bool,
    wrote_at: Option<usize>,
    posts: Vec<PostRecord>,
}

impl TurnFacts {
    fn owes(&self) -> bool {
        self.by_person || self.wrote_at.is_some()
    }

    fn shows(&self, ended: bool) -> TurnShows {
        PostedTurn {
            ended,
            by_person: self.by_person,
            wrote_at: self.wrote_at,
            posted_at: self.posts.last().map(|post| post.after_events),
        }
        .shows()
    }
}

/// Whether a conversation that shows only posts shows `message`: the person
/// wrote it, themselves or through an app or a plugin.
pub fn message_shows(message: &UserMessage) -> bool {
    matches!(
        message.sender(),
        MessageSender::Person | MessageSender::App(_) | MessageSender::Plugin(_)
    )
}

impl PostedTurns {
    /// `None` for a conversation that shows everything.
    pub(crate) fn of(snapshot: &SessionSnapshot) -> Option<Self> {
        let posts = snapshot.posts.as_ref()?;
        let mut turns: HashMap<String, TurnFacts> = HashMap::new();
        let mut before: Option<&str> = None;
        for record in &snapshot.invocations {
            let id = record.request.execution_id.as_str();
            // A turn sent again answers for the one it goes on with, and one
            // Nessa sent by itself for the turn before it.
            let by_person = match &record.resumed_from {
                Some(source) => turns.get(source.as_str()).is_none_or(TurnFacts::owes),
                None if hidden_input(record) => before
                    .and_then(|before| turns.get(before))
                    .is_some_and(TurnFacts::owes),
                None => message_shows(&record.request.user_message),
            };
            before = Some(id);
            if let Some((target, offset)) = injected_place(record, false)
                .filter(|_| message_shows(&record.request.user_message))
            {
                if let Some(target) = turns.get_mut(target) {
                    target.wrote_at = target.wrote_at.max(Some(offset));
                }
            }
            turns.insert(
                id.to_owned(),
                TurnFacts {
                    by_person,
                    ..TurnFacts::default()
                },
            );
        }
        for post in posts {
            if let Some(turn) = turns.get_mut(post.turn.as_str()) {
                turn.posts.push(post.clone());
            }
        }
        Some(Self(turns))
    }

    /// Leaves in `view` only what a conversation that shows only posts shows.
    pub(crate) fn cut_view(&self, view: &mut ConversationView) {
        view.posts_only = Some(true);
        for message in &mut view.messages {
            self.cut(message);
        }
        for pending in &mut view.pending {
            if !self.by_person(&pending.execution_id) {
                blank(pending);
            }
        }
        let kept: std::collections::HashSet<(&str, &str)> = view
            .messages
            .iter()
            .flat_map(|message| {
                message
                    .parts
                    .iter()
                    .filter(|part| part.kind == "tool")
                    .map(|part| (message.execution_id.as_str(), part.tool_id.as_str()))
            })
            .collect();
        view.tools
            .retain(|tool| kept.contains(&(tool.execution_id.as_str(), tool.tool_id.as_str())));
    }

    /// A turn not in the history yet has nothing to show but that it works.
    fn by_person(&self, execution: &str) -> bool {
        self.0.get(execution).is_none_or(|turn| turn.by_person)
    }

    fn cut(&self, message: &mut ConversationMessage) {
        let unknown = TurnFacts {
            by_person: true,
            ..TurnFacts::default()
        };
        let facts = self.0.get(&message.execution_id).unwrap_or(&unknown);
        if !facts.by_person {
            message.user_text.clear();
            message.attachments.clear();
            message.files.clear();
            message.uploads.clear();
            message.artifact = None;
            message.app = None;
            message.agent = None;
            message.plugin = None;
        }
        if message.status == ConversationMessageStatus::Injected {
            return;
        }
        message.plan = None;
        let ended = !matches!(
            message.status,
            ConversationMessageStatus::Running | ConversationMessageStatus::Queued
        );
        let mut parts: Vec<ConversationPart> = Vec::new();
        for (index, post) in facts.posts.iter().enumerate() {
            let offset = parts
                .last()
                .map_or(0, |last| last.offset + 1)
                .max(post.after_events);
            parts.push(ConversationPart {
                message_id: Some(format!("post-{index}")),
                offset,
                kind: "text".into(),
                text: post.text.as_str().to_owned(),
                tool_id: String::new(),
                notice_id: String::new(),
                notice_kind: String::new(),
            });
        }
        if facts.shows(ended) == TurnShows::Reply {
            let after = parts.last().map_or(0, |last| last.offset + 1);
            let mut reply = last_words(&message.parts);
            if reply.is_empty() && parts.is_empty() {
                // It said nothing at all: what it did is the only answer.
                return;
            }
            for (index, part) in reply.iter_mut().enumerate() {
                part.offset = part.offset.max(after + index);
            }
            parts.extend(reply);
        }
        message.parts = parts;
        message.starts_at = None;
        message.retained_text = message.parts.iter().map(|part| part.text.len()).sum();
    }
}

fn blank(pending: &mut ConversationPending) {
    pending.text.clear();
    pending.attachments.clear();
    pending.files.clear();
    pending.uploads.clear();
    pending.app = None;
    pending.agent = None;
    pending.plugin = None;
}

/// The last run of text in `parts`, with no tool call inside it.
fn last_words(parts: &[ConversationPart]) -> Vec<ConversationPart> {
    let Some(end) = parts
        .iter()
        .rposition(|part| part.kind == "text" && !part.text.trim().is_empty())
    else {
        return Vec::new();
    };
    let start = parts[..end]
        .iter()
        .rposition(|part| part.kind == "tool")
        .map_or(0, |tool| tool + 1);
    parts[start..=end]
        .iter()
        .filter(|part| part.kind == "text")
        .cloned()
        .collect()
}

/// Whether the reply `execution` ended with shows: always in a conversation
/// that shows everything, and in one that shows only posts when the person
/// wrote and no post came after.
pub fn reply_shows(snapshot: &SessionSnapshot, execution: &str) -> bool {
    PostedTurns::of(snapshot).is_none_or(|turns| {
        turns
            .0
            .get(execution)
            .is_some_and(|turn| turn.shows(true) == TurnShows::Reply)
    })
}
