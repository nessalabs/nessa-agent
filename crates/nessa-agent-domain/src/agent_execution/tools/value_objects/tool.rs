#![deny(missing_docs)]

use super::{
    json::{is_json, is_json_object},
    McpTool, ToolCallId,
};
use crate::agent_execution::ExecutionError;

/// An untrusted path description, not a resolved file or permission to access it.
/// Relative and remote paths are valid; no host filesystem normalization occurs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilePath(String);
impl FilePath {
    /// Preserve `value` exactly, rejecting an empty path or embedded NUL with
    /// [`ExecutionError::InvalidPath`]. Does not resolve, authorize, or access it.
    pub fn new(value: impl Into<String>) -> Result<Self, ExecutionError> {
        let value = value.into();
        if value.is_empty() || value.contains('\0') {
            return Err(ExecutionError::InvalidPath);
        }
        Ok(Self(value))
    }
    /// Borrow the original path spelling, including relative/remote syntax.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Provider-reported category used for display and review, not execution policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolKind {
    /// Inspects resource content.
    Read,
    /// Reports resource modification.
    Edit,
    /// Searches resources or content.
    Search,
    /// Retrieves remote content.
    Fetch,
    /// Runs a command or other executable activity.
    Execute,
    /// Plans or coordinates agent work.
    Think,
    /// Removes a resource.
    Delete,
    /// Moves or renames a resource.
    Move,
    /// Reports a provider mode transition.
    SwitchMode,
    /// A provider activity outside the recognized categories.
    Other,
}

/// Last provider-reported progress; completion does not independently verify effects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolStatus {
    /// Announced but not reported as executing.
    Pending,
    /// Reported as executing.
    Running,
    /// Provider reported successful completion.
    Completed,
    /// Provider reported failure; partial effects may remain.
    Failed,
}
/// An observed path and optional provider-reported line number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileLocation {
    path: FilePath,
    line: Option<u32>,
}
impl FileLocation {
    /// Retain `path` and optional `line` without filesystem lookup. Line numbering
    /// is supplied by the producer; this value does not normalize or reject zero.
    pub fn new(path: FilePath, line: Option<u32>) -> Self {
        Self { path, line }
    }
    /// Borrow the unresolved path reported by the provider.
    pub fn path(&self) -> &FilePath {
        &self.path
    }
    /// Return the reported line number, or None when no line was supplied.
    pub fn line(&self) -> Option<u32> {
        self.line
    }
}
/// Immutable sparse update addressed to a tool. None omits a field; Some(empty)
/// explicitly clears it. This is input to the entity, not its accumulated state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolCallUpdate {
    id: ToolCallId,
    title: Option<String>,
    kind: Option<ToolKind>,
    status: Option<ToolStatus>,
    locations: Option<Vec<FileLocation>>,
    content: Option<Vec<ToolContent>>,
    // Boxed: most tools are not MCP calls, and an observation is held (and
    // undone) inline in larger values.
    mcp_tool: Option<Box<McpTool>>,
    /// Arguments the gateway's connection saw for this call. None leaves any
    /// already observed as they were: an update that does not repeat them
    /// does not clear them.
    mcp_arguments: Option<McpCallArguments>,
    /// The input the agent reported for this call. None leaves any already
    /// observed as it was.
    input: Option<ToolCallInput>,
}
impl ToolCallUpdate {
    /// Own one sparse update for `id`. `title`, `kind`, and `status` replace their
    /// fields when present; `locations` and `content` replace whole collections.
    /// None leaves a field untouched; present empty strings/vectors clear it.
    /// No tool is executed and no observation is changed by construction.
    pub fn new(
        id: ToolCallId,
        title: Option<String>,
        kind: Option<ToolKind>,
        status: Option<ToolStatus>,
        locations: Option<Vec<FileLocation>>,
        content: Option<Vec<ToolContent>>,
    ) -> Self {
        Self {
            id,
            title,
            kind,
            status,
            locations,
            content,
            mcp_tool: None,
            mcp_arguments: None,
            input: None,
        }
    }
    /// This update with `content` as its replacement content collection, which
    /// replaces any the update carried. Returns a replacement; the original
    /// value is consumed, never changed in place.
    pub fn with_content(self, content: Vec<ToolContent>) -> Self {
        Self {
            content: Some(content),
            ..self
        }
    }
    /// This update, also naming the MCP server and tool the call was made to.
    /// Returns a replacement; the original value is consumed, never changed in
    /// place. Without it the update leaves any identity already observed as it
    /// was: an MCP identity is observed once and not cleared.
    pub fn with_mcp_tool(self, mcp_tool: McpTool) -> Self {
        Self {
            mcp_tool: Some(Box::new(mcp_tool)),
            ..self
        }
    }
    /// This update, also carrying the arguments the gateway's connection saw.
    /// Returns a replacement; the original value is consumed, never changed
    /// in place. Without them the update leaves any arguments already
    /// observed as they were.
    pub fn with_mcp_arguments(self, arguments: McpCallArguments) -> Self {
        Self {
            mcp_arguments: Some(arguments),
            ..self
        }
    }
    /// This update, also carrying the input the agent reported for the call.
    /// Returns a replacement; the original value is consumed, never changed
    /// in place. Without it the update leaves any input already observed as
    /// it was.
    pub fn with_input(self, input: ToolCallInput) -> Self {
        Self {
            input: Some(input),
            ..self
        }
    }
    /// Tool identity to which this update must be applied.
    pub fn id(&self) -> &ToolCallId {
        &self.id
    }
    /// Replacement display title; None leaves the observed title untouched.
    pub fn title(&self) -> &Option<String> {
        &self.title
    }
    /// Replacement category; None retains the previous observation.
    pub fn kind(&self) -> &Option<ToolKind> {
        &self.kind
    }
    /// Replacement progress; None retains the previous observation.
    pub fn status(&self) -> &Option<ToolStatus> {
        &self.status
    }
    /// Replacement location collection; Some(empty) explicitly clears it.
    pub fn locations(&self) -> &Option<Vec<FileLocation>> {
        &self.locations
    }
    /// Replacement content collection; Some(empty) explicitly clears it.
    pub fn content(&self) -> &Option<Vec<ToolContent>> {
        &self.content
    }
    /// The MCP server and tool this update names; None leaves the observed one.
    pub fn mcp_tool(&self) -> Option<&McpTool> {
        self.mcp_tool.as_deref()
    }
    /// Arguments the gateway's connection saw; None leaves the observed ones.
    pub fn mcp_arguments(&self) -> Option<&McpCallArguments> {
        self.mcp_arguments.as_ref()
    }
    /// The input the agent reported; None leaves the observed one.
    pub fn input(&self) -> Option<&ToolCallInput> {
        self.input.as_ref()
    }
    /// Retained title, path, content, MCP identity and argument allocations,
    /// including vector and box storage. ToolCall accounts for retained
    /// identities in addition to these observation bytes.
    pub fn payload_bytes(&self) -> usize {
        self.payload_bytes_up_to(usize::MAX)
    }
    /// [`Self::payload_bytes`], stopping once the count passes `limit`. A
    /// result above `limit` says only that the payload is larger than `limit`,
    /// so sizing an oversized update does not walk all of its elements.
    pub fn payload_bytes_up_to(&self, limit: usize) -> usize {
        ToolObservation::measure_payload(
            &self.title,
            &self.locations,
            &self.content,
            &self.mcp_tool,
            &self.mcp_arguments,
            &self.input,
            limit,
        )
    }
}

/// Immutable snapshot of what has been observed about a tool, without identity.
/// None means the field has not been observed. ToolCall owns identity and replaces
/// this value when accepting an update; previously captured snapshots stay unchanged.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ToolObservation {
    title: Option<String>,
    kind: Option<ToolKind>,
    status: Option<ToolStatus>,
    locations: Option<Vec<FileLocation>>,
    content: Option<Vec<ToolContent>>,
    // Boxed: most tools are not MCP calls, and an observation is held (and
    // undone) inline in larger values.
    mcp_tool: Option<Box<McpTool>>,
    mcp_arguments: Option<McpCallArguments>,
    input: Option<ToolCallInput>,
}
/// Moved prior fields for a reversible entity-owned observation replacement.
#[doc(hidden)]
pub struct ToolObservationUndo {
    previous: ToolObservation,
    changed: [bool; 8],
}
impl ToolObservation {
    /// Last observed display title; None means no title has been observed.
    pub fn title(&self) -> &Option<String> {
        &self.title
    }
    /// Last observed category; None means it is still unknown.
    pub fn kind(&self) -> &Option<ToolKind> {
        &self.kind
    }
    /// Last observed progress; None means it is still unknown.
    pub fn status(&self) -> &Option<ToolStatus> {
        &self.status
    }
    /// Last observed locations; None is unknown, Some(empty) is an explicit empty list.
    pub fn locations(&self) -> &Option<Vec<FileLocation>> {
        &self.locations
    }
    /// Last observed content; None is unknown, Some(empty) is an explicit empty list.
    pub fn content(&self) -> &Option<Vec<ToolContent>> {
        &self.content
    }
    /// The MCP server and tool the call was made to; None where no update has
    /// named one — a harness's own tool, or a harness that does not say.
    pub fn mcp_tool(&self) -> Option<&McpTool> {
        self.mcp_tool.as_deref()
    }
    /// Arguments the gateway's connection saw for this call; None where no
    /// update has carried them.
    pub fn mcp_arguments(&self) -> Option<&McpCallArguments> {
        self.mcp_arguments.as_ref()
    }
    /// The input the agent last reported for this call; None where no update
    /// has carried one.
    pub fn input(&self) -> Option<&ToolCallInput> {
        self.input.as_ref()
    }
    /// Retained payload allocation in bytes, including vector capacity. Saturates at
    /// usize::MAX on overflow; excludes fixed identity/entity storage.
    pub fn payload_bytes(&self) -> usize {
        self.payload_bytes_up_to(usize::MAX)
    }
    /// [`Self::payload_bytes`], stopping once the count passes `limit`. A
    /// result above `limit` says only that the payload is larger than `limit`.
    pub fn payload_bytes_up_to(&self, limit: usize) -> usize {
        Self::measure_payload(
            &self.title,
            &self.locations,
            &self.content,
            &self.mcp_tool,
            &self.mcp_arguments,
            &self.input,
            limit,
        )
    }
    /// A complete update for `id` that rebuilds this observation from nothing:
    /// every observed field present, so applying it to an empty observation
    /// yields an equal one. Clones the payload.
    #[doc(hidden)]
    pub fn as_update(&self, id: ToolCallId) -> ToolCallUpdate {
        ToolCallUpdate {
            id,
            title: self.title.clone(),
            kind: self.kind,
            status: self.status,
            locations: self.locations.clone(),
            content: self.content.clone(),
            mcp_tool: self.mcp_tool.clone(),
            mcp_arguments: self.mcp_arguments.clone(),
            input: self.input.clone(),
        }
    }
    #[doc(hidden)]
    pub fn payload_bytes_after(&self, update: &ToolCallUpdate) -> usize {
        Self::measure_payload(
            if update.title.is_some() {
                &update.title
            } else {
                &self.title
            },
            if update.locations.is_some() {
                &update.locations
            } else {
                &self.locations
            },
            if update.content.is_some() {
                &update.content
            } else {
                &self.content
            },
            if update.mcp_tool.is_some() {
                &update.mcp_tool
            } else {
                &self.mcp_tool
            },
            if update.mcp_arguments.is_some() {
                &update.mcp_arguments
            } else {
                &self.mcp_arguments
            },
            if update.input.is_some() {
                &update.input
            } else {
                &self.input
            },
            usize::MAX,
        )
    }
    fn measure_payload(
        title: &Option<String>,
        locations: &Option<Vec<FileLocation>>,
        content: &Option<Vec<ToolContent>>,
        mcp_tool: &Option<Box<McpTool>>,
        mcp_arguments: &Option<McpCallArguments>,
        input: &Option<ToolCallInput>,
        limit: usize,
    ) -> usize {
        let mut bytes = title.as_ref().map_or(0, String::capacity);
        bytes = bytes.saturating_add(mcp_tool.as_ref().map_or(0, |tool| {
            size_of::<McpTool>().saturating_add(tool.payload_bytes())
        }));
        bytes = bytes.saturating_add(mcp_arguments.as_ref().map_or(0, |arguments| {
            size_of::<McpCallArguments>().saturating_add(arguments.as_str().len())
        }));
        bytes = bytes.saturating_add(input.as_ref().map_or(0, |input| {
            size_of::<ToolCallInput>().saturating_add(input.as_str().len())
        }));
        if let Some(locations) = locations {
            bytes = bytes.saturating_add(
                locations
                    .capacity()
                    .saturating_mul(size_of::<FileLocation>()),
            );
            for location in locations {
                if bytes > limit {
                    return bytes;
                }
                bytes = bytes.saturating_add(location.path.0.capacity());
            }
        }
        if let Some(content) = content {
            bytes =
                bytes.saturating_add(content.capacity().saturating_mul(size_of::<ToolContent>()));
            for item in content {
                if bytes > limit {
                    return bytes;
                }
                bytes = bytes.saturating_add(item.payload_bytes());
            }
        }
        bytes
    }
    /// Consume this snapshot and return a replacement using supplied `update` fields.
    /// Omitted fields retain their previous values; present empty fields clear them.
    /// Owned fields move without cloning. The value carries no tool or execution
    /// identity, so this operation does not validate correlation or update a session;
    /// a different MCP identity replaces the earlier one here, and only the session's
    /// tool entity refuses that (`ExecutionError::DifferentMcpTool`).
    /// Session-owned tool updates validate identities before constructing a replacement.
    /// Providers can use this to build a review snapshot from a sparse tool report.
    pub fn with_update(self, update: ToolCallUpdate) -> Self {
        self.with_reversible_update(update).0
    }
    #[doc(hidden)]
    pub fn with_reversible_update(self, update: ToolCallUpdate) -> (Self, ToolObservationUndo) {
        let changed = [
            update.title.is_some(),
            update.kind.is_some(),
            update.status.is_some(),
            update.locations.is_some(),
            update.content.is_some(),
            update.mcp_tool.is_some(),
            update.mcp_arguments.is_some(),
            update.input.is_some(),
        ];
        let mut previous = self;
        let next = Self {
            title: update.title.or_else(|| previous.title.take()),
            kind: update.kind.or_else(|| previous.kind.take()),
            status: update.status.or_else(|| previous.status.take()),
            locations: update.locations.or_else(|| previous.locations.take()),
            content: update.content.or_else(|| previous.content.take()),
            mcp_tool: update.mcp_tool.or_else(|| previous.mcp_tool.take()),
            mcp_arguments: update
                .mcp_arguments
                .or_else(|| previous.mcp_arguments.take()),
            input: update.input.or_else(|| previous.input.take()),
        };
        (next, ToolObservationUndo { previous, changed })
    }
    #[doc(hidden)]
    pub fn restored(self, undo: ToolObservationUndo) -> Self {
        let Self {
            title,
            kind,
            status,
            locations,
            content,
            mcp_tool,
            mcp_arguments,
            input,
        } = self;
        let ToolObservationUndo { previous, changed } = undo;
        Self {
            title: if changed[0] { previous.title } else { title },
            kind: if changed[1] { previous.kind } else { kind },
            status: if changed[2] { previous.status } else { status },
            locations: if changed[3] {
                previous.locations
            } else {
                locations
            },
            content: if changed[4] {
                previous.content
            } else {
                content
            },
            mcp_tool: if changed[5] {
                previous.mcp_tool
            } else {
                mcp_tool
            },
            mcp_arguments: if changed[6] {
                previous.mcp_arguments
            } else {
                mcp_arguments
            },
            input: if changed[7] { previous.input } else { input },
        }
    }
}
/// The largest structured result retained, in UTF-8 bytes of its JSON text.
/// A result past it is not kept; the adapter says so in text instead.
pub const MAX_STRUCTURED_RESULT_BYTES: usize = 64 * 1024;

/// The most an MCP tool call's arguments may be, in UTF-8 bytes of their JSON
/// text. One bound for a review, for an app's own call, and for the arguments
/// the gateway's connection carries on the conversation view: the product
/// schema publishes it as `maxMcpArgumentsBytes`, and
/// `nessa-conversation/tests/conversation/agreement.rs` holds the three together.
/// Past it the arguments are not kept. JSON cut short is not the call's
/// arguments.
pub const MAX_MCP_ARGUMENTS_BYTES: usize = 32 * 1024;

/// The arguments of one MCP tool call, as the gateway's connection saw them:
/// one JSON object, encoded, at most [`MAX_MCP_ARGUMENTS_BYTES`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct McpCallArguments(Box<str>);

impl McpCallArguments {
    /// Own `json` when it is one JSON object within [`MAX_MCP_ARGUMENTS_BYTES`].
    /// The length is checked first, so a longer text is refused before it is
    /// read as JSON.
    ///
    /// # Errors
    ///
    /// [`ExecutionError::ValueTooLong`] past the bound, and
    /// [`ExecutionError::InvalidMcpCallArguments`] when `json` is not one
    /// JSON object.
    pub fn new(json: impl Into<String>) -> Result<Self, ExecutionError> {
        let json = json.into();
        if json.len() > MAX_MCP_ARGUMENTS_BYTES {
            return Err(ExecutionError::ValueTooLong {
                field: "mcp tool arguments",
                max_bytes: MAX_MCP_ARGUMENTS_BYTES,
            });
        }
        if !is_json_object(&json) {
            return Err(ExecutionError::InvalidMcpCallArguments);
        }
        Ok(Self(json.into_boxed_str()))
    }

    /// The encoded object, exactly as it was kept.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The most the input an agent reports for one tool call may be, in UTF-8
/// bytes of its JSON text. The product schema states it as the bound of
/// `ConversationTool.input`, and `nessa-conversation/tests/conversation/agreement.rs`
/// holds the two together. Past it the input is not kept: JSON cut short is
/// not the call's input.
pub const MAX_TOOL_INPUT_BYTES: usize = 32 * 1024;

/// The input an agent reported for one tool call (ACP `rawInput`): one JSON
/// object, encoded, at most [`MAX_TOOL_INPUT_BYTES`]. What the agent says it
/// asked for, for display; it authorizes nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolCallInput(Box<str>);

impl ToolCallInput {
    /// Own `json` when it is one JSON object within [`MAX_TOOL_INPUT_BYTES`].
    /// The length is checked first, so a longer text is refused before it is
    /// read as JSON.
    ///
    /// # Errors
    ///
    /// [`ExecutionError::ValueTooLong`] past the bound, and
    /// [`ExecutionError::InvalidToolInput`] when `json` is not one JSON object.
    pub fn new(json: impl Into<String>) -> Result<Self, ExecutionError> {
        let json = json.into();
        if json.len() > MAX_TOOL_INPUT_BYTES {
            return Err(ExecutionError::ValueTooLong {
                field: "tool input",
                max_bytes: MAX_TOOL_INPUT_BYTES,
            });
        }
        if !is_json_object(&json) {
            return Err(ExecutionError::InvalidToolInput);
        }
        Ok(Self(json.into_boxed_str()))
    }

    /// The encoded object, exactly as it was kept.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Immutable provider-reported text, file change, or structured result for
/// observation and review. Construction preserves exact text, including empty
/// strings, and compacts text allocations. This value never applies a change or
/// authorizes filesystem access.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolContent {
    value: ToolContentValue,
}
#[derive(Clone, Debug, PartialEq, Eq)]
enum ToolContentValue {
    Text(Box<str>),
    Structured(Box<str>),
    Diff {
        path: FilePath,
        old: Option<Box<str>>,
        new: Box<str>,
    },
}
/// Borrowed inspection of immutable tool content; all payload references are shared.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolContentView<'a> {
    /// Exact observed text, including empty or whitespace-only text.
    Text(&'a str),
    /// A tool's structured result (MCP `structuredContent`), as the JSON text
    /// the adapter wrote it in. Beside the result's text, never instead of it.
    Structured(&'a str),
    /// A described file change; observing it does not apply or verify the change.
    Diff {
        /// Unresolved resource path supplied by the provider.
        path: &'a FilePath,
        /// Prior text when supplied; None differs from explicitly empty text.
        old: Option<&'a str>,
        /// Replacement text, which may be empty.
        new: &'a str,
    },
}
impl ToolContent {
    /// Own exact observed `text`, including empty text, without I/O or validation.
    /// Discards input spare capacity; creates no execution or permission authority.
    pub fn text(text: impl Into<String>) -> Self {
        Self {
            value: ToolContentValue::Text(text.into().into_boxed_str()),
        }
    }
    /// Own a tool's structured result as `json`, the JSON text an adapter
    /// serialized it to, kept exactly. Its syntax is checked (one JSON value,
    /// RFC 8259) so nothing downstream receives text it cannot read as JSON;
    /// nothing in the domain reads inside it.
    ///
    /// # Errors
    ///
    /// [`ExecutionError::ValueTooLong`] past [`MAX_STRUCTURED_RESULT_BYTES`],
    /// checked first, and [`ExecutionError::InvalidStructuredResult`] for text
    /// that is not one JSON value.
    pub fn structured(json: impl Into<String>) -> Result<Self, ExecutionError> {
        let json = json.into();
        if json.len() > MAX_STRUCTURED_RESULT_BYTES {
            return Err(ExecutionError::ValueTooLong {
                field: "structured tool result",
                max_bytes: MAX_STRUCTURED_RESULT_BYTES,
            });
        }
        if !is_json(&json) {
            return Err(ExecutionError::InvalidStructuredResult);
        }
        Ok(Self {
            value: ToolContentValue::Structured(json.into_boxed_str()),
        })
    }
    /// Describe a change to unresolved `path` with optional prior `old` text and
    /// replacement `new` text. None means prior text was not supplied; Some(empty)
    /// records explicitly empty prior text. Empty replacement text is valid.
    /// Compacts both text allocations without applying or authorizing the change.
    pub fn diff(path: FilePath, old: Option<String>, new: impl Into<String>) -> Self {
        Self {
            value: ToolContentValue::Diff {
                path,
                old: old.map(String::into_boxed_str),
                new: new.into().into_boxed_str(),
            },
        }
    }
    /// Inspect the content through shared references, without copying or mutation.
    /// Borrowed text cannot expose an in-place edit of this value:
    ///
    /// ```compile_fail
    /// use nessa_agent_domain::agent_execution::tools::{ToolContent, ToolContentView};
    /// let content = ToolContent::text("original");
    /// if let ToolContentView::Text(text) = content.view() {
    ///     text.push_str(" changed");
    /// }
    /// ```
    pub fn view(&self) -> ToolContentView<'_> {
        match &self.value {
            ToolContentValue::Text(text) => ToolContentView::Text(text),
            ToolContentValue::Structured(json) => ToolContentView::Structured(json),
            ToolContentValue::Diff { path, old, new } => ToolContentView::Diff {
                path,
                old: old.as_deref(),
                new,
            },
        }
    }
    /// Retained variable payload bytes: compact text lengths and the path's actual
    /// allocation capacity. Collection slots are measured by the owning observation.
    pub fn payload_bytes(&self) -> usize {
        match &self.value {
            ToolContentValue::Text(text) | ToolContentValue::Structured(text) => text.len(),
            ToolContentValue::Diff { path, old, new } => path
                .0
                .capacity()
                .saturating_add(old.as_ref().map_or(0, |text| text.len()))
                .saturating_add(new.len()),
        }
    }
}

#[cfg(test)]
mod reversible_tests {
    use super::*;

    fn content_pointer(observation: &ToolObservation) -> *const ToolContent {
        observation.content().as_ref().unwrap().as_ptr()
    }

    #[test]
    fn sparse_replacement_and_rollback_move_existing_large_payloads() {
        let id = ToolCallId::new("tool").unwrap();
        let original = ToolObservation::default().with_update(ToolCallUpdate::new(
            id.clone(),
            Some("t".repeat(1024 * 1024)),
            None,
            None,
            None,
            Some(vec![ToolContent::text("c".repeat(1024 * 1024))]),
        ));
        let title = original.title().as_ref().unwrap().as_ptr();
        let content = content_pointer(&original);
        let (replacement, undo) = original.with_reversible_update(ToolCallUpdate::new(
            id.clone(),
            Some("new title".into()),
            None,
            Some(ToolStatus::Running),
            None,
            None,
        ));
        assert_eq!(content_pointer(&replacement), content);
        assert_eq!(undo.previous.title().as_ref().unwrap().as_ptr(), title);
        assert!(undo.previous.content().is_none());
        let restored = replacement.restored(undo);
        assert_eq!(restored.title().as_ref().unwrap().as_ptr(), title);
        assert_eq!(content_pointer(&restored), content);
        assert_eq!(restored.status(), &None);
        let (cleared, undo) = restored.with_reversible_update(ToolCallUpdate::new(
            id,
            None,
            None,
            None,
            None,
            Some(Vec::new()),
        ));
        assert!(cleared.content().as_ref().unwrap().is_empty());
        assert_eq!(content_pointer(&undo.previous), content);
        let restored = cleared.restored(undo);
        assert_eq!(restored.title().as_ref().unwrap().as_ptr(), title);
        assert_eq!(content_pointer(&restored), content);
    }

    #[test]
    fn an_observation_rebuilt_from_its_update_is_the_same_observation() {
        let id = ToolCallId::new("tool").unwrap();
        let full = ToolObservation::default().with_update(
            ToolCallUpdate::new(
                id.clone(),
                Some("title".into()),
                Some(ToolKind::Fetch),
                Some(ToolStatus::Failed),
                Some(vec![FileLocation::new(
                    FilePath::new("a").unwrap(),
                    Some(2),
                )]),
                Some(vec![
                    ToolContent::text("text"),
                    ToolContent::structured("{}").unwrap(),
                ]),
            )
            .with_mcp_tool(McpTool::new("server", "tool").unwrap()),
        );
        let update = full.as_update(id.clone());
        assert_eq!(update.id(), &id);
        assert_eq!(ToolObservation::default().with_update(update), full);
        let empty = ToolObservation::default();
        assert_eq!(empty.clone().with_update(empty.as_update(id)), empty);
    }

    #[test]
    fn rollback_restores_the_mcp_identity_an_update_replaced_or_left() {
        let id = ToolCallId::new("tool").unwrap();
        let bare = || ToolCallUpdate::new(id.clone(), None, None, None, None, None);
        let first = McpTool::new("first", "tool").unwrap();
        let second = McpTool::new("second", "tool").unwrap();
        let original = ToolObservation::default().with_update(bare().with_mcp_tool(first.clone()));
        let (replaced, undo) =
            original.with_reversible_update(bare().with_mcp_tool(second.clone()));
        assert_eq!(replaced.mcp_tool(), Some(&second));
        assert_eq!(replaced.restored(undo).mcp_tool(), Some(&first));
        let original = ToolObservation::default().with_update(bare().with_mcp_tool(first.clone()));
        let (kept, undo) = original.with_reversible_update(bare());
        assert_eq!(kept.mcp_tool(), Some(&first));
        assert_eq!(kept.restored(undo).mcp_tool(), Some(&first));
        let (named, undo) =
            ToolObservation::default().with_reversible_update(bare().with_mcp_tool(first));
        assert!(named.mcp_tool().is_some());
        assert_eq!(named.restored(undo).mcp_tool(), None);
    }

    #[test]
    fn a_tool_input_is_one_object_within_the_bound_and_rollback_restores_it() {
        let at_the_bound = format!(r#"{{"a":"{}"}}"#, "x".repeat(MAX_TOOL_INPUT_BYTES - 8));
        assert!(ToolCallInput::new(at_the_bound.clone()).is_ok());
        assert!(matches!(
            ToolCallInput::new(format!("{at_the_bound} ")),
            Err(ExecutionError::ValueTooLong {
                field: "tool input",
                ..
            })
        ));
        assert_eq!(
            // One instantiation (String) meets every arm: the coverage gate
            // scores a generic function by its best single instantiation.
            ToolCallInput::new(String::from("[1]")).unwrap_err(),
            ExecutionError::InvalidToolInput
        );
        let id = ToolCallId::new("tool").unwrap();
        let bare = || ToolCallUpdate::new(id.clone(), None, None, None, None, None);
        let input = ToolCallInput::new(r#"{"cmd":"ls"}"#).unwrap();
        let original = ToolObservation::default().with_update(bare().with_input(input.clone()));
        assert_eq!(original.input(), Some(&input));
        assert!(original.payload_bytes() >= input.as_str().len());
        // Sizing an update counts its input in place of the observed one.
        let longer = ToolCallInput::new(r#"{"cmd":"ls -la"}"#).unwrap();
        assert_eq!(
            original.payload_bytes_after(&bare()),
            original.payload_bytes()
        );
        assert_eq!(
            original.payload_bytes_after(&bare().with_input(longer)),
            original.payload_bytes() + 4
        );
        // The gate scores this function per test binary, so this one names
        // the MCP arguments arm too.
        let arguments = McpCallArguments::new(String::from(r#"{"q":1}"#)).unwrap();
        assert_eq!(
            original.payload_bytes_after(&bare().with_mcp_arguments(arguments.clone())),
            original.payload_bytes() + size_of::<McpCallArguments>() + arguments.as_str().len()
        );
        let (kept, undo) = original.clone().with_reversible_update(bare());
        assert_eq!(kept.input(), Some(&input));
        assert_eq!(kept.restored(undo).input(), Some(&input));
        let (replaced, undo) =
            original.with_reversible_update(bare().with_input(ToolCallInput::new("{}").unwrap()));
        assert_eq!(replaced.input().map(ToolCallInput::as_str), Some("{}"));
        let rebuilt = ToolObservation::default().with_update(replaced.clone().as_update(id));
        assert_eq!(rebuilt, replaced);
        assert_eq!(replaced.restored(undo).input(), Some(&input));
    }

    #[test]
    fn mcp_call_arguments_are_one_object_within_the_bound_and_an_update_keeps_them() {
        let at_the_bound = format!(r#"{{"a":"{}"}}"#, "x".repeat(MAX_MCP_ARGUMENTS_BYTES - 8));
        assert_eq!(at_the_bound.len(), MAX_MCP_ARGUMENTS_BYTES);
        let kept = McpCallArguments::new(at_the_bound.clone()).unwrap();
        assert_eq!(kept.as_str(), at_the_bound);
        assert!(matches!(
            McpCallArguments::new(format!("{at_the_bound} ")),
            Err(ExecutionError::ValueTooLong {
                field: "mcp tool arguments",
                max_bytes: MAX_MCP_ARGUMENTS_BYTES,
            })
        ));
        assert_eq!(
            McpCallArguments::new("[1]").unwrap_err(),
            ExecutionError::InvalidMcpCallArguments
        );
        assert_eq!(
            McpCallArguments::new("null").unwrap_err(),
            ExecutionError::InvalidMcpCallArguments
        );
        let id = ToolCallId::new("tool").unwrap();
        let bare = || ToolCallUpdate::new(id.clone(), None, None, None, None, None);
        let arguments = McpCallArguments::new(r#"{"city":"Oslo"}"#).unwrap();
        let original =
            ToolObservation::default().with_update(bare().with_mcp_arguments(arguments.clone()));
        assert_eq!(original.mcp_arguments(), Some(&arguments));
        let (kept, undo) = original.clone().with_reversible_update(bare());
        assert_eq!(kept.mcp_arguments(), Some(&arguments));
        assert_eq!(kept.restored(undo).mcp_arguments(), Some(&arguments));
        let (replaced, undo) = original.with_reversible_update(
            bare().with_mcp_arguments(McpCallArguments::new("{}").unwrap()),
        );
        assert_eq!(
            replaced.mcp_arguments().map(McpCallArguments::as_str),
            Some("{}")
        );
        let rebuilt = ToolObservation::default().with_update(replaced.clone().as_update(id));
        assert_eq!(
            rebuilt.mcp_arguments().map(McpCallArguments::as_str),
            Some("{}")
        );
        assert_eq!(replaced.restored(undo).mcp_arguments(), Some(&arguments));
    }
}
