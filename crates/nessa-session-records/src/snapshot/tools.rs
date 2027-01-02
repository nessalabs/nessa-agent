use nessa_agent_domain::agent_execution::tools::*;
use nessa_agent_ports::agent_execution::{
    executions::limits::validate_observation_id, sessions::storage::StorageError,
};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Tool {
    pub id: String,
    title: Option<String>,
    kind: Option<Kind>,
    status: Option<Status>,
    locations: Option<Vec<Location>>,
    content: Option<Vec<Content>>,
    /// Absent in a record of a tool no update named an MCP identity for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mcp_tool: Option<Mcp>,
    /// Absent when no update carried the arguments the gateway's connection saw.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mcp_arguments: Option<String>,
    /// Absent when no update carried the input the agent reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    input: Option<String>,
    /// Absent when no update carried a provider tool name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tool_name: Option<String>,
    /// Absent while running or on records saved before outcome classification.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    outcome_class: Option<SavedToolOutcome>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
enum SavedToolOutcome {
    Ok,
    DeniedByPerson,
    DeniedByPolicy,
    CancelledByStop,
    TimedOut,
    NonZeroExit { code: i32 },
    McpTransportFailure,
    ProviderToolError,
}
impl From<ToolOutcomeClass> for SavedToolOutcome {
    fn from(outcome: ToolOutcomeClass) -> Self {
        match outcome {
            ToolOutcomeClass::Ok => Self::Ok,
            ToolOutcomeClass::DeniedByPerson => Self::DeniedByPerson,
            ToolOutcomeClass::DeniedByPolicy => Self::DeniedByPolicy,
            ToolOutcomeClass::CancelledByStop => Self::CancelledByStop,
            ToolOutcomeClass::TimedOut => Self::TimedOut,
            ToolOutcomeClass::NonZeroExit { code } => Self::NonZeroExit { code },
            ToolOutcomeClass::McpTransportFailure => Self::McpTransportFailure,
            ToolOutcomeClass::ProviderToolError => Self::ProviderToolError,
        }
    }
}
impl From<SavedToolOutcome> for ToolOutcomeClass {
    fn from(outcome: SavedToolOutcome) -> Self {
        match outcome {
            SavedToolOutcome::Ok => Self::Ok,
            SavedToolOutcome::DeniedByPerson => Self::DeniedByPerson,
            SavedToolOutcome::DeniedByPolicy => Self::DeniedByPolicy,
            SavedToolOutcome::CancelledByStop => Self::CancelledByStop,
            SavedToolOutcome::TimedOut => Self::TimedOut,
            SavedToolOutcome::NonZeroExit { code } => Self::NonZeroExit { code },
            SavedToolOutcome::McpTransportFailure => Self::McpTransportFailure,
            SavedToolOutcome::ProviderToolError => Self::ProviderToolError,
        }
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Mcp {
    server: String,
    tool: String,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Location {
    path: String,
    line: Option<u32>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
enum Content {
    Text(String),
    Structured(String),
    Diff {
        path: String,
        old: Option<String>,
        new: String,
    },
}
#[derive(Serialize, Deserialize)]
enum Kind {
    Fetch,
    Execute,
    Think,
    Delete,
    Move,
    SwitchMode,

    Read,
    Edit,
    Search,
    Other,
}
#[derive(Serialize, Deserialize)]
enum Status {
    Pending,
    Running,
    Completed,
    Failed,
}
struct ToolAsked<'a> {
    mcp_tool: Option<&'a McpTool>,
    mcp_arguments: Option<&'a McpCallArguments>,
    input: Option<&'a ToolCallInput>,
    tool_name: Option<&'a str>,
    outcome_class: Option<ToolOutcomeClass>,
}
impl From<&ToolCallUpdate> for Tool {
    fn from(value: &ToolCallUpdate) -> Self {
        Self::fields(
            value.id(),
            value.title(),
            value.kind(),
            value.status(),
            value.locations(),
            value.content(),
            ToolAsked {
                mcp_tool: value.mcp_tool(),
                mcp_arguments: value.mcp_arguments(),
                input: value.input(),
                tool_name: value.tool_name(),
                outcome_class: value.outcome_class(),
            },
        )
    }
}
impl Tool {
    pub(super) fn observation(id: &ToolCallId, value: &ToolObservation) -> Self {
        Self::fields(
            id,
            value.title(),
            value.kind(),
            value.status(),
            value.locations(),
            value.content(),
            ToolAsked {
                mcp_tool: value.mcp_tool(),
                mcp_arguments: value.mcp_arguments(),
                input: value.input(),
                tool_name: value.tool_name(),
                outcome_class: value.outcome_class(),
            },
        )
    }
    fn fields(
        id: &ToolCallId,
        title: &Option<String>,
        kind: &Option<ToolKind>,
        status: &Option<ToolStatus>,
        locations: &Option<Vec<FileLocation>>,
        content: &Option<Vec<ToolContent>>,
        asked: ToolAsked<'_>,
    ) -> Self {
        let mcp_tool = asked.mcp_tool.map(|tool| Mcp {
            server: tool.server().into(),
            tool: tool.tool().into(),
        });
        let mcp_arguments = asked.mcp_arguments.map(|value| value.as_str().to_owned());
        Self {
            id: id.as_str().into(),
            title: title.clone(),
            kind: kind.map(|kind| match kind {
                ToolKind::Read => Kind::Read,
                ToolKind::Edit => Kind::Edit,
                ToolKind::Search => Kind::Search,
                ToolKind::Fetch => Kind::Fetch,
                ToolKind::Execute => Kind::Execute,
                ToolKind::Think => Kind::Think,
                ToolKind::Delete => Kind::Delete,
                ToolKind::Move => Kind::Move,
                ToolKind::SwitchMode => Kind::SwitchMode,
                ToolKind::Other => Kind::Other,
            }),
            status: status.map(|status| match status {
                ToolStatus::Pending => Status::Pending,
                ToolStatus::Running => Status::Running,
                ToolStatus::Completed => Status::Completed,
                ToolStatus::Failed => Status::Failed,
            }),
            locations: locations.as_ref().map(|values| {
                values
                    .iter()
                    .map(|value| Location {
                        path: value.path().as_str().into(),
                        line: value.line(),
                    })
                    .collect()
            }),
            content: content.as_ref().map(|values| {
                values
                    .iter()
                    .map(|value| match value.view() {
                        ToolContentView::Text(text) => Content::Text(text.into()),
                        ToolContentView::Structured(json) => Content::Structured(json.into()),
                        ToolContentView::Diff { path, old, new } => Content::Diff {
                            path: path.as_str().into(),
                            old: old.map(str::to_owned),
                            new: new.into(),
                        },
                    })
                    .collect()
            }),
            mcp_tool,
            mcp_arguments,
            input: asked.input.map(|value| value.as_str().to_owned()),
            tool_name: asked.tool_name.map(str::to_owned),
            outcome_class: asked.outcome_class.map(Into::into),
        }
    }
    pub(super) fn decode(self) -> Result<ToolCallUpdate, StorageError> {
        validate_observation_id(&self.id).map_err(corrupt)?;
        let mcp_tool = self
            .mcp_tool
            .map(|value| McpTool::new(value.server, value.tool).map_err(corrupt))
            .transpose()?;
        let mcp_arguments = self
            .mcp_arguments
            .map(McpCallArguments::new)
            .transpose()
            .map_err(corrupt)?;
        let input = self
            .input
            .map(ToolCallInput::new)
            .transpose()
            .map_err(corrupt)?;
        if let Some(name) = self.tool_name.as_deref() {
            validate_tool_name(name).map_err(corrupt)?;
        }
        let mut update = ToolCallUpdate::new(
            ToolCallId::new(self.id).map_err(corrupt)?,
            self.title,
            self.kind.map(|kind| match kind {
                Kind::Read => ToolKind::Read,
                Kind::Edit => ToolKind::Edit,
                Kind::Search => ToolKind::Search,
                Kind::Fetch => ToolKind::Fetch,
                Kind::Execute => ToolKind::Execute,
                Kind::Think => ToolKind::Think,
                Kind::Delete => ToolKind::Delete,
                Kind::Move => ToolKind::Move,
                Kind::SwitchMode => ToolKind::SwitchMode,
                Kind::Other => ToolKind::Other,
            }),
            self.status.map(|status| match status {
                Status::Pending => ToolStatus::Pending,
                Status::Running => ToolStatus::Running,
                Status::Completed => ToolStatus::Completed,
                Status::Failed => ToolStatus::Failed,
            }),
            self.locations
                .map(|values| {
                    values
                        .into_iter()
                        .map(|value| {
                            Ok(FileLocation::new(
                                FilePath::new(value.path).map_err(corrupt)?,
                                value.line,
                            ))
                        })
                        .collect::<Result<_, StorageError>>()
                })
                .transpose()?,
            self.content
                .map(|values| {
                    values
                        .into_iter()
                        .map(|value| {
                            Ok(match value {
                                Content::Text(text) => ToolContent::text(text),
                                Content::Structured(json) => {
                                    ToolContent::structured(json).map_err(corrupt)?
                                }
                                Content::Diff { path, old, new } => ToolContent::diff(
                                    FilePath::new(path).map_err(corrupt)?,
                                    old,
                                    new,
                                ),
                            })
                        })
                        .collect::<Result<_, StorageError>>()
                })
                .transpose()?,
        );
        if let Some(mcp_tool) = mcp_tool {
            update = update.with_mcp_tool(mcp_tool);
        }
        if let Some(arguments) = mcp_arguments {
            update = update.with_mcp_arguments(arguments);
        }
        if let Some(input) = input {
            update = update.with_input(input);
        }
        if let Some(tool_name) = self.tool_name {
            update = update.with_tool_name(tool_name);
        }
        if let Some(outcome_class) = self.outcome_class {
            update = update.with_outcome_class(outcome_class.into());
        }
        Ok(update)
    }
    pub(super) fn decode_observation(self) -> Result<(ToolCallId, ToolObservation), StorageError> {
        let update = self.decode()?;
        let id = update.id().clone();
        Ok((id, ToolObservation::default().with_update(update)))
    }
}
pub(super) fn corrupt(error: impl std::fmt::Display) -> StorageError {
    StorageError::Corrupt(error.to_string())
}
