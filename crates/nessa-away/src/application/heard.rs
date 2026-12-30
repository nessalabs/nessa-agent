use nessa_agent_domain::agent_execution::{
    executions::{ExecutionId, MessageChunk, Resumption},
    tools::{
        FilePath, ToolCallId, ToolCallInput, ToolCallUpdate, ToolContent, ToolKind, ToolStatus,
    },
};
use nessa_agent_ports::agent_execution::executions::ExecutionUpdate;
use nessa_contract_sessions::shapes::SessionMessageStatus;
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Position {
    pub part: usize,
    pub byte: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct View {
    #[serde(default)]
    messages: Vec<Message>,
    #[serde(default)]
    changed_views: Vec<Card>,
    #[serde(default)]
    pending: Vec<Pending>,
    #[serde(default)]
    pub tools: Vec<Tool>,
    #[serde(default)]
    pub permissions: Vec<ReviewEntry>,
    #[serde(default)]
    pub questions: Vec<QuestionEntry>,
}

impl View {
    pub fn message(&self, execution: &str) -> Option<&Message> {
        self.messages
            .iter()
            .find(|message| message.turn_id == execution)
    }

    fn cards(&self) -> impl Iterator<Item = &Card> {
        self.messages
            .iter()
            .flat_map(|message| &message.views)
            .chain(&self.changed_views)
    }

    pub fn try_after(&self, id: &str) -> Option<String> {
        let successor = |id: &ExecutionId| Resumption::of(id).successor();
        let first = successor(&ExecutionId::new(id).ok()?);
        std::iter::successors(first, successor)
            .find(|next| self.has(next.as_str()))
            .map(|next| next.as_str().to_owned())
    }

    pub fn last_try(&self, id: &str) -> String {
        std::iter::successors(Some(id.to_owned()), |id| self.try_after(id))
            .last()
            .unwrap_or_else(|| id.to_owned())
    }

    pub fn has(&self, id: &str) -> bool {
        self.message(id).is_some() || self.is_waiting(id)
    }

    pub fn runs(&self, id: &str) -> bool {
        self.is_waiting(id) || self.message(id).is_some_and(|message| !message.is_over())
    }

    fn is_waiting(&self, id: &str) -> bool {
        self.pending.iter().any(|pending| pending.turn_id == id)
    }
}

#[derive(Deserialize)]
pub(super) struct Page {
    pub messages: Vec<Message>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Pending {
    turn_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ReviewEntry {
    pub review_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct QuestionEntry {
    pub question_set_id: String,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Message {
    pub turn_id: String,
    pub status: SessionMessageStatus,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    retry_owed: bool,
    #[serde(default)]
    starts_at: Option<Position>,
    #[serde(default)]
    parts: Vec<Part>,
    #[serde(default)]
    views: Vec<Card>,
}

impl Message {
    pub fn is_over(&self) -> bool {
        !self.retry_owed
            && !matches!(
                self.status,
                SessionMessageStatus::Queued | SessionMessageStatus::Running
            )
    }

    pub fn start(&self) -> Position {
        self.starts_at.unwrap_or_default()
    }
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Card {
    view_id: String,
    version: String,
    state: String,
    fallback: String,
    #[serde(default)]
    message: Option<Draft>,
}

impl Card {
    fn revision(&self) -> &str {
        self.version.split('.').next().unwrap_or_default()
    }
}

#[derive(Clone, Deserialize)]
struct Draft {
    to: String,
    #[serde(default)]
    subject: Option<String>,
    text: String,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Part {
    kind: String,
    #[serde(default)]
    text: String,
    #[serde(default)]
    tool_id: String,
}

#[derive(Clone, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(super) struct Tool {
    turn_id: String,
    tool_id: String,
    title: String,
    kind: String,
    status: String,
    #[serde(default)]
    input: String,
    #[serde(default)]
    details: String,
    #[serde(default)]
    changes: Vec<Change>,
}

#[derive(Clone, Deserialize, PartialEq, Eq)]
struct Change {
    path: String,
    #[serde(default)]
    before: Option<String>,
    after: String,
}

#[derive(Default)]
pub(super) struct Heard {
    next: Position,
    tools: HashMap<String, Tool>,
    cards: HashMap<String, String>,
}

impl Heard {
    pub fn since(view: &View) -> Self {
        let cards = view
            .cards()
            .map(|card| (card.view_id.clone(), card.revision().to_owned()))
            .collect();
        Self {
            cards,
            ..Self::default()
        }
    }

    pub fn next_try(self) -> Self {
        Self {
            cards: self.cards,
            ..Self::default()
        }
    }

    pub fn cards(&mut self, view: &View) -> Vec<ExecutionUpdate> {
        let mut updates = Vec::new();
        for card in view.cards() {
            self.hear_card(card, &mut updates);
        }
        updates
    }

    pub fn missed(&self, start: Position) -> bool {
        start > self.next
    }

    pub fn fresh(
        &mut self,
        earlier: Vec<Message>,
        message: &Message,
        tools: &[Tool],
    ) -> Vec<ExecutionUpdate> {
        let mut updates = Vec::new();
        for page in earlier.iter().chain([message]) {
            let start = page.start();
            for (index, part) in page.parts.iter().enumerate() {
                let from = Position {
                    part: start.part + index,
                    byte: if index == 0 { start.byte } else { 0 },
                };
                self.hear(from, part, message, tools, &mut updates);
            }
        }
        for tool in tools.iter().filter(|tool| tool.turn_id == message.turn_id) {
            if self.tools.contains_key(&tool.tool_id) {
                self.hear_tool(tool, &mut updates);
            }
        }
        updates
    }

    fn hear_card(&mut self, card: &Card, updates: &mut Vec<ExecutionUpdate>) {
        let revision = card.revision();
        let told = self
            .cards
            .get(&card.view_id)
            .is_some_and(|it| it == revision);
        if told || card.state != "open" {
            return;
        }
        self.cards.insert(card.view_id.clone(), revision.to_owned());
        let draft = card
            .message
            .as_ref()
            .map(|draft| match &draft.subject {
                Some(subject) => format!("\n\n{}, {subject}: {}", draft.to, draft.text),
                None => format!("\n\n{}: {}", draft.to, draft.text),
            })
            .unwrap_or_default();
        let words = format!("\n\n{}{draft}\n\n", card.fallback);
        updates.push(ExecutionUpdate::Message(MessageChunk::text(&words)));
    }

    fn hear(
        &mut self,
        from: Position,
        part: &Part,
        message: &Message,
        tools: &[Tool],
        updates: &mut Vec<ExecutionUpdate>,
    ) {
        let end = from.byte + part.text.len();
        if from.part < self.next.part {
            return;
        }
        let known = if from.part == self.next.part {
            self.next.byte.saturating_sub(from.byte)
        } else {
            0
        };
        self.next = Position {
            part: from.part,
            byte: end.max(if from.part == self.next.part {
                self.next.byte
            } else {
                0
            }),
        };
        if part.kind == "tool" {
            let tool = tools
                .iter()
                .find(|tool| tool.turn_id == message.turn_id && tool.tool_id == part.tool_id);
            if let Some(tool) = tool {
                self.hear_tool(tool, updates);
            }
            return;
        }
        let Some(text) = part.text.get(known..).filter(|text| !text.is_empty()) else {
            return;
        };
        match part.kind.as_str() {
            "text" => updates.push(ExecutionUpdate::Message(MessageChunk::text(text))),
            "thought" => updates.push(ExecutionUpdate::Message(MessageChunk::thought(text))),
            _ => {}
        }
    }

    fn hear_tool(&mut self, tool: &Tool, updates: &mut Vec<ExecutionUpdate>) {
        if self.tools.get(&tool.tool_id) == Some(tool) {
            return;
        }
        let Ok(id) = ToolCallId::new(tool.tool_id.clone()) else {
            return;
        };
        let mut content = Vec::new();
        if !tool.details.is_empty() {
            content.push(ToolContent::text(tool.details.clone()));
        }
        for change in &tool.changes {
            if let Ok(path) = FilePath::new(change.path.clone()) {
                content.push(ToolContent::diff(
                    path,
                    change.before.clone(),
                    change.after.clone(),
                ));
            }
        }
        let mut update = ToolCallUpdate::new(
            id,
            Some(tool.title.clone()),
            Some(kind_of(&tool.kind)),
            Some(status_of(&tool.status)),
            None,
            Some(content),
        );
        if let Ok(input) = ToolCallInput::new(tool.input.clone()) {
            update = update.with_input(input);
        }
        self.tools.insert(tool.tool_id.clone(), tool.clone());
        updates.push(ExecutionUpdate::Tool(update));
    }
}

fn kind_of(name: &str) -> ToolKind {
    match name {
        "read" => ToolKind::Read,
        "edit" => ToolKind::Edit,
        "search" => ToolKind::Search,
        "fetch" => ToolKind::Fetch,
        "execute" => ToolKind::Execute,
        "think" => ToolKind::Think,
        "delete" => ToolKind::Delete,
        "move" => ToolKind::Move,
        "switch_mode" => ToolKind::SwitchMode,
        _ => ToolKind::Other,
    }
}

fn status_of(name: &str) -> ToolStatus {
    match name {
        "pending" => ToolStatus::Pending,
        "completed" => ToolStatus::Completed,
        "failed" => ToolStatus::Failed,
        _ => ToolStatus::Running,
    }
}

#[cfg(test)]
#[path = "../../tests/application/heard.rs"]
mod tests;
