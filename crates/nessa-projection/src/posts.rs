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
use super::projection::injected_place;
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
    /// Its message shows ([`message_shows`]).
    shown: bool,
    /// It answers the person: its own message shows, or it goes on with a
    /// turn that answers them.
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

/// Whether a conversation that shows only posts shows `message` as any other
/// does. Only another agent's is left out: a thread's report, or what another
/// chat's agent sent. So a turn is taken as one the person need not hear of
/// only when that is on record, and any other answers for itself.
pub fn message_shows(message: &UserMessage) -> bool {
    !matches!(message.sender(), MessageSender::Agent(_))
}

impl PostedTurns {
    /// `None` for a conversation that shows everything.
    pub(crate) fn of(snapshot: &SessionSnapshot) -> Option<Self> {
        let posts = snapshot.posts.as_ref()?;
        let mut turns: HashMap<String, TurnFacts> = HashMap::new();
        for record in &snapshot.invocations {
            let id = record.request.execution_id.as_str();
            let shown = message_shows(&record.request.user_message);
            let by_person = shown
                || record
                    .resumed_from
                    .as_ref()
                    .and_then(|source| turns.get(source.as_str()))
                    .is_some_and(TurnFacts::owes);
            if let Some((target, offset)) = injected_place(record, false).filter(|_| shown) {
                if let Some(target) = turns.get_mut(target) {
                    target.wrote_at = target.wrote_at.max(Some(offset));
                }
            }
            turns.insert(
                id.to_owned(),
                TurnFacts {
                    shown,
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
            if !self.shown(&pending.execution_id) {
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
    fn shown(&self, execution: &str) -> bool {
        self.0.get(execution).is_none_or(|turn| turn.shown)
    }

    fn cut(&self, message: &mut ConversationMessage) {
        let unknown = TurnFacts {
            shown: true,
            by_person: true,
            ..TurnFacts::default()
        };
        let facts = self.0.get(&message.execution_id).unwrap_or(&unknown);
        if !facts.shown {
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
            let part = ConversationPart {
                message_id: Some(format!("post-{index}")),
                offset: post.after_events,
                kind: "text".into(),
                text: post.text.as_str().to_owned(),
                tool_id: String::new(),
                notice_id: String::new(),
                notice_kind: String::new(),
            };
            push_after(&mut parts, vec![part]);
        }
        if facts.shows(ended) == TurnShows::Reply {
            // What it said before the person wrote does not answer them.
            let from = facts.wrote_at.unwrap_or(0);
            let since = message.parts.partition_point(|part| part.offset < from);
            let since = &message.parts[since..];
            let reply = last_words(since);
            if reply.is_empty() && message.status == ConversationMessageStatus::Completed {
                // Done without a word: what it did is the only answer.
                push_after(&mut parts, since.to_vec());
            } else {
                push_after(&mut parts, reply);
            }
        }
        if ended && message.status != ConversationMessageStatus::Completed {
            // Why Nessa stopped a turn is a notice in it.
            let notices = message
                .parts
                .iter()
                .filter(|part| part.kind == "local_notice")
                .cloned()
                .collect();
            push_after(&mut parts, notices);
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

/// `more` after `parts`, each at an offset past the one before it.
fn push_after(parts: &mut Vec<ConversationPart>, more: Vec<ConversationPart>) {
    for mut part in more {
        let after = parts.last().map_or(0, |last| last.offset + 1);
        part.offset = part.offset.max(after);
        parts.push(part);
    }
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

/// How many events of `execution` came before the reply it shows can begin,
/// or `None` when it shows no reply: from its start in a conversation that
/// shows everything, and in one that shows only posts from where the person
/// last wrote, when no post came after.
pub fn reply_from(snapshot: &SessionSnapshot, execution: &str) -> Option<usize> {
    let Some(turns) = PostedTurns::of(snapshot) else {
        return Some(0);
    };
    let turn = turns.0.get(execution)?;
    (turn.shows(true) == TurnShows::Reply).then(|| turn.wrote_at.unwrap_or(0))
}
