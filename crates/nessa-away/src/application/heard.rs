use nessa_agent_domain::agent_execution::{
    executions::MessageChunk,
    tools::{
        FilePath, ToolCallId, ToolCallInput, ToolCallUpdate, ToolContent, ToolKind, ToolStatus,
    },
};
use nessa_agent_ports::agent_execution::executions::ExecutionUpdate;
use nessa_contract_sessions::shapes::ConversationMessageStatus;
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
            .find(|message| message.execution_id == execution)
    }

    pub fn is_waiting(&self, execution: &str) -> bool {
        self.pending
            .iter()
            .any(|pending| pending.execution_id == execution)
    }
}

#[derive(Deserialize)]
pub(super) struct Page {
    pub messages: Vec<Message>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Pending {
    execution_id: String,
}

#[derive(Deserialize)]
pub(super) struct ReviewEntry {
    pub review: String,
}

#[derive(Deserialize)]
pub(super) struct QuestionEntry {
    pub question: String,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Message {
    pub execution_id: String,
    pub status: ConversationMessageStatus,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    starts_at: Option<Position>,
    #[serde(default)]
    parts: Vec<Part>,
}

impl Message {
    pub fn start(&self) -> Position {
        self.starts_at.unwrap_or_default()
    }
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
    execution_id: String,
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
}

impl Heard {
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
        for tool in tools
            .iter()
            .filter(|tool| tool.execution_id == message.execution_id)
        {
            if self.tools.contains_key(&tool.tool_id) {
                self.hear_tool(tool, &mut updates);
            }
        }
        updates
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
            let tool = tools.iter().find(|tool| {
                tool.execution_id == message.execution_id && tool.tool_id == part.tool_id
            });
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
