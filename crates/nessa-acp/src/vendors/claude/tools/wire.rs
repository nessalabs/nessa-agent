use crate::fields::{identifier, MAX_IDENTIFIER_BYTES};
use crate::json_rpc::{json_fits, protocol};
use crate::tools::wire::{path, tool_call as acp_tool_call};
use nessa_agent_domain::agent_execution::tools::{McpTool, ToolCallId, ToolCallUpdate};
use nessa_agent_ports::agent_execution::agents::AgentError;
use nessa_agent_ports::agent_execution::executions::MAX_TOOLS;
use nessa_agent_ports::agent_execution::tools::ToolReviewInput;
use serde::Deserialize;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
/// What the pinned harness offers that Nessa must not let an agent reach.
///
/// Admission is otherwise open — see [`enabled_name`] — so this list is the
/// whole of that boundary, and it is read against one pinned harness version,
/// which startup verifies. Reviewing a tool is not the same as owning what it
/// does: an approval says "yes, do this", and these do it somewhere Nessa
/// cannot see, account for, or stop.
///
/// Grouped by what would escape, not by name:
///
/// 1. Execution outside Shepherd. `Monitor` takes a shell command or a
///    WebSocket and streams it back, which is `Bash` by another door.
/// 2. Permission-mode changes, which would rewrite the policy the rest of
///    this profile depends on.
/// 3. Work that outlives the execution that asked for it: scheduled prompts
///    that survive a restart, workflow scripts that spawn their own agents,
///    and worktree switches that move the checkout underneath one.
/// 4. Effects on services beyond this machine, which belong to the user's
///    account rather than to a local conversation.
///
/// These names go to the harness as both `disallowedTools` and permission
/// `deny`. The pinned Claude SDK canonicalizes historical names before matching:
/// `KillShell` becomes `TaskStop` and `BashOutput` becomes `TaskOutput`. This
/// list uses the canonical names so its text and its effective boundary agree.
/// A name added here must be checked against that normalization: this list and
/// the harness must deny the same set for admission to be open safely.
pub(in crate::vendors::claude) const DISALLOWED_TOOLS: &[&str] = &[
    "Bash",
    "TaskOutput",
    "TaskStop",
    "Monitor",
    "REPL",
    "EnterPlanMode",
    "ExitPlanMode",
    "Workflow",
    "CronCreate",
    "CronDelete",
    "CronList",
    "ScheduleWakeup",
    "EnterWorktree",
    "ExitWorktree",
    "Artifact",
    "PushNotification",
    "RemoteTrigger",
    "SendFeedback",
];
/// The namespace the harness gives every tool of a configured MCP server.
pub(in crate::vendors::claude) const MCP_NAMESPACE: &str = "mcp__";
fn bounded_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}
/// Whether Nessa's permission owner may review a call to this tool.
///
/// The harness's own built-in tools are all reviewable: the model reaches them
/// through deferred schema loading, and which ones exist is the pinned
/// harness's fact, not a list Nessa can keep current. Enumerating them refused
/// executions outright — a whole turn died on the first tool Nessa had not
/// heard of — so admission asks the two questions Nessa does own instead.
/// Tools Nessa denies outright stay denied, and an MCP name must belong to a
/// configured server rather than merely look like one.
fn enabled_name(name: &str, mcp_prefixes: &[String]) -> bool {
    if !bounded_name(name) || DISALLOWED_TOOLS.contains(&name) {
        return false;
    }
    if name.starts_with(MCP_NAMESPACE) {
        return mcp_prefixes
            .iter()
            .any(|prefix| names_tool_of(name, prefix));
    }
    true
}
/// The configured MCP server and tool a harness tool name names, or `None`.
///
/// The harness names an MCP tool `mcp__<server>__<tool>`. A configured server
/// name holds no `__` and neither starts nor ends with `_`
/// (`StdioMcpServer::problem`), so at most one configured prefix fits a name;
/// it is split at that prefix. Were two to fit, the call would be left without
/// an identity rather than given a guessed one — its tool row and text result
/// unchanged. The tool part is
/// the harness's spelling, in which every character outside `[A-Za-z0-9_-]`
/// has become `_`.
fn mcp_tool(name: &str, mcp_prefixes: &[String]) -> Option<McpTool> {
    let mut fitting = mcp_prefixes
        .iter()
        .filter(|prefix| names_tool_of(name, prefix));
    let prefix = fitting.next()?;
    if fitting.next().is_some() {
        return None;
    }
    let server = prefix
        .strip_prefix(MCP_NAMESPACE)?
        .strip_suffix(MCP_SEPARATOR)?;
    McpTool::new(server, &name[prefix.len()..]).ok()
}
/// Whether `name` names a tool of the server whose harness prefix is `prefix`
/// (`mcp__<server>__`): it starts with the prefix and names something after it.
/// Admission and the MCP identity both ask this, so they cannot disagree.
fn names_tool_of(name: &str, prefix: &str) -> bool {
    name.starts_with(prefix) && name.len() > prefix.len()
}
/// What separates the server from the tool in a harness MCP tool name.
pub(in crate::vendors::claude) const MCP_SEPARATOR: &str = "__";
/// What this binding knows about one tool call it has observed.
///
/// A call it will not put to a host is still a call the agent made, and the
/// person watching should see it happen. Refusing the frame outright hid the
/// tool *and* ended the turn; keeping the observation lets the tool row appear
/// and leaves the refusal where it can be answered — the permission request.
///
/// A reviewable call also keeps the latest object `rawInput`. Claude's
/// permission `toolCall` is an ACP tool-call update, so the name and the query
/// may already have arrived on an earlier frame and be absent from the request
/// that asks for the review. Forgetting that input declined the review as
/// unreadable and, because the sparse request also omitted the name, unnamed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::vendors::claude) enum ObservedTool {
    /// A name this binding will put to a host, retained for the review.
    Reviewable {
        name: String,
        /// Latest object input that fit the retention budget. `None` means
        /// nothing is cached: this call never carried an object that fit, or
        /// a later value could not be retained and the previous one was
        /// cleared.
        arguments_json: Option<Box<str>>,
    },
    /// A name it will not. The name is deliberately not retained: an unbounded
    /// one would be retained here for the rest of the execution, and the frame
    /// that asks for the review carries the name again for the record.
    Declined,
}

impl ObservedTool {
    fn name(&self) -> Option<&str> {
        match self {
            Self::Reviewable { name, .. } => Some(name),
            Self::Declined => None,
        }
    }

    fn arguments_json(&self) -> Option<&str> {
        match self {
            Self::Reviewable { arguments_json, .. } => arguments_json.as_deref(),
            Self::Declined => None,
        }
    }

    /// Whether these two observations are the same tool, ignoring input.
    ///
    /// A query update replaces `rawInput` without becoming a different tool.
    /// Comparing the whole value would treat that replacement as an identity
    /// change and end the turn on the update that made the review readable.
    fn same_identity(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Declined, Self::Declined) => true,
            (Self::Reviewable { name: left, .. }, Self::Reviewable { name: right, .. }) => {
                left == right
            }
            _ => false,
        }
    }
}

/// How much original tool input one execution may retain for later reviews.
const MAX_RETAINED_INPUT_BYTES: usize = 1024 * 1024;

pub(in crate::vendors::claude) fn retained_tool_name(
    names: &HashMap<String, ObservedTool>,
    id: &str,
) -> Option<String> {
    names
        .get(id)
        .and_then(ObservedTool::name)
        .map(str::to_owned)
}

pub(in crate::vendors::claude) fn retained_tool_arguments(
    names: &HashMap<String, ObservedTool>,
    id: &str,
) -> Option<String> {
    names
        .get(id)
        .and_then(ObservedTool::arguments_json)
        .map(str::to_owned)
}

/// Arguments this frame itself supplies, when they fit the retention budget.
///
/// A finished call clears the review cache inside [`tool_call`]. The trace
/// still records input this frame carried. An omitted or unusable value is
/// `None`, so the caller does not invent arguments from the cache.
pub(in crate::vendors::claude) fn frame_trace_arguments(
    value: &Value,
    names: &HashMap<String, ObservedTool>,
) -> Option<Box<str>> {
    let id = identifier(value, "toolCallId").ok()?;
    match cache_input(names, id, supplied_input(value)) {
        CachedInput::Replace(encoded) => Some(encoded),
        CachedInput::Cleared | CachedInput::Unchanged => None,
    }
}

const MAX_PARENT_CHAIN_DEPTH: usize = 64;

#[derive(Clone, Default)]
pub(in crate::vendors::claude) struct ParentTools {
    top_level: HashSet<String>,
    subagents: HashMap<String, ToolCallId>,
    latest_unretained: Option<(String, ToolCallId)>,
}

enum ParentAction {
    NoChange,
    RecordTopLevel,
    RecordSubagent(ToolCallId),
    TransientSubagent(ToolCallId),
}

impl ParentTools {
    pub(in crate::vendors::claude) fn clear(&mut self) {
        self.top_level.clear();
        self.subagents.clear();
        self.latest_unretained = None;
    }

    pub(in crate::vendors::claude) fn root_of(&self, id: &str) -> Option<ToolCallId> {
        let mut current = self.subagents.get(id).or_else(|| {
            self.latest_unretained
                .as_ref()
                .filter(|(latest_id, _)| latest_id == id)
                .map(|(_, parent)| parent)
        })?;
        for _ in 0..MAX_PARENT_CHAIN_DEPTH {
            let Some(next) = self.subagents.get(current.as_str()) else {
                return Some(current.clone());
            };
            current = next;
        }
        Some(current.clone())
    }

    fn max_descendant_hops(&self, target: &str) -> usize {
        if !self
            .subagents
            .values()
            .any(|parent| parent.as_str() == target)
        {
            return 0;
        }
        let mut frontier: Vec<&str> = vec![target];
        let mut depth = 0usize;
        while !frontier.is_empty() {
            let mut next = Vec::new();
            for (child, parent) in &self.subagents {
                if frontier.contains(&parent.as_str()) {
                    next.push(child.as_str());
                }
            }
            if next.is_empty() {
                break;
            }
            depth += 1;
            if depth > MAX_PARENT_CHAIN_DEPTH {
                return depth;
            }
            frontier = next;
        }
        depth
    }

    fn prepare(
        &self,
        value: &Value,
        id: &str,
        is_declined: bool,
    ) -> Result<ParentAction, AgentError> {
        let Some(raw) = frame_parent_tool_id(value)? else {
            if let Some((latest_id, latest_parent)) = &self.latest_unretained {
                if latest_id == id {
                    return Ok(ParentAction::TransientSubagent(latest_parent.clone()));
                }
            }
            if self.subagents.contains_key(id)
                || self.top_level.contains(id)
                || self.top_level.len() >= MAX_TOOLS
            {
                return Ok(ParentAction::NoChange);
            }
            return Ok(ParentAction::RecordTopLevel);
        };
        if raw == id {
            return Err(protocol("tool cannot be its own parent"));
        }
        if self.top_level.contains(id) {
            return Err(protocol("tool parent identity changed"));
        }
        let direct = ToolCallId::new(raw).map_err(|error| protocol(&error.to_string()))?;
        let mut current = direct.as_str();
        let mut ancestor_hops = 0usize;
        while let Some(next) = self.subagents.get(current) {
            if next.as_str() == id {
                return Err(protocol("tool parent cycle"));
            }
            ancestor_hops += 1;
            if ancestor_hops >= MAX_PARENT_CHAIN_DEPTH {
                return Err(protocol("tool parent chain too deep"));
            }
            current = next.as_str();
        }
        if let Some(existing) = self.subagents.get(id) {
            if existing != &direct {
                return Err(protocol("tool parent identity changed"));
            }
            return Ok(ParentAction::NoChange);
        }
        let descendant_hops = self.max_descendant_hops(id);
        if descendant_hops
            .saturating_add(1)
            .saturating_add(ancestor_hops)
            > MAX_PARENT_CHAIN_DEPTH
        {
            return Err(protocol("tool parent chain too deep"));
        }
        if let Some((latest_id, latest_parent)) = &self.latest_unretained {
            if latest_id == id {
                if latest_parent != &direct {
                    return Err(protocol("tool parent identity changed"));
                }
                return Ok(ParentAction::TransientSubagent(direct));
            }
        }
        if self.subagents.len() >= MAX_TOOLS {
            if is_declined {
                return Ok(ParentAction::TransientSubagent(direct));
            }
            return Err(protocol("tool count limit exceeded"));
        }
        Ok(ParentAction::RecordSubagent(direct))
    }

    fn apply(&mut self, id: String, action: ParentAction) {
        match action {
            ParentAction::NoChange => {
                self.latest_unretained = None;
            }
            ParentAction::RecordTopLevel => {
                self.latest_unretained = None;
                self.top_level.insert(id);
            }
            ParentAction::RecordSubagent(parent) => {
                self.latest_unretained = None;
                self.subagents.insert(id, parent);
            }
            ParentAction::TransientSubagent(parent) => {
                self.latest_unretained = Some((id, parent));
            }
        }
    }
}

pub(in crate::vendors::claude) fn tool_call(
    value: &Value,
    names: &mut HashMap<String, ObservedTool>,
    parents: &mut ParentTools,
    mcp_prefixes: &[String],
) -> Result<ToolCallUpdate, AgentError> {
    let mut update = acp_tool_call(value)?;
    let id = identifier(value, "toolCallId")?.to_owned();
    let cached = if call_finished(value) {
        CachedInput::Cleared
    } else {
        cache_input(names, &id, supplied_input(value))
    };
    let (declared, pending_cache) = if let Some(name) = frame_tool_name(value)? {
        let observed = if enabled_name(name, mcp_prefixes) {
            if let Some(tool) = mcp_tool(name, mcp_prefixes) {
                let qualified = format!("{}/{}", tool.server(), tool.tool());
                if nessa_agent_domain::agent_execution::tools::is_valid_tool_name(&qualified) {
                    update = update.with_tool_name(qualified);
                }
                update = update.with_mcp_tool(tool);
            } else if nessa_agent_domain::agent_execution::tools::is_valid_tool_name(name) {
                update = update.with_tool_name(name);
            }
            let arguments_json = match cached {
                CachedInput::Replace(encoded) => Some(encoded),
                CachedInput::Cleared => None,
                CachedInput::Unchanged => names
                    .get(&id)
                    .and_then(ObservedTool::arguments_json)
                    .map(Box::from),
            };
            ObservedTool::Reviewable {
                name: name.to_owned(),
                arguments_json,
            }
        } else {
            if nessa_agent_domain::agent_execution::tools::is_valid_tool_name(name) {
                update = update.with_tool_name(name);
            }
            ObservedTool::Declined
        };
        if names
            .get(&id)
            .is_some_and(|old| !old.same_identity(&observed))
        {
            return Err(protocol("tool identity changed"));
        }
        let retain_name = if names.len() >= MAX_TOOLS && !names.contains_key(&id) {
            if observed == ObservedTool::Declined {
                false
            } else {
                return Err(protocol("tool count limit exceeded"));
            }
        } else {
            true
        };
        (Some((observed, retain_name)), None)
    } else {
        (None, Some(cached))
    };
    let is_declined = declared
        .as_ref()
        .is_some_and(|(observed, _)| *observed == ObservedTool::Declined);
    let parent_action = parents.prepare(value, &id, is_declined)?;
    if let Some((observed, retain_name)) = declared {
        if retain_name {
            names.insert(id.clone(), observed);
        }
    } else if let (Some((retained_name, slot)), Some(cached)) = (
        names.get_mut(&id).and_then(|tool| match tool {
            ObservedTool::Reviewable {
                name,
                arguments_json,
            } => Some((name.clone(), arguments_json)),
            ObservedTool::Declined => None,
        }),
        pending_cache,
    ) {
        if update.tool_name().is_none() {
            let candidate = match mcp_tool(&retained_name, mcp_prefixes) {
                Some(mcp) => format!("{}/{}", mcp.server(), mcp.tool()),
                None => retained_name,
            };
            if nessa_agent_domain::agent_execution::tools::is_valid_tool_name(&candidate) {
                update = update.with_tool_name(candidate);
            }
        }
        match cached {
            CachedInput::Replace(encoded) => *slot = Some(encoded),
            CachedInput::Cleared => *slot = None,
            CachedInput::Unchanged => {}
        }
    } else if update.tool_name().is_none() {
        if let Some(kind) = *update.kind() {
            update = update.with_tool_name(crate::tools::wire::kind_spelling(kind));
        }
    }
    parents.apply(id, parent_action);
    Ok(update)
}

fn frame_parent_tool_id(value: &Value) -> Result<Option<&str>, AgentError> {
    match value.pointer("/_meta/claudeCode/parentToolUseId") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(parent)) => {
            if parent.trim().is_empty() || parent.len() > MAX_IDENTIFIER_BYTES {
                return Err(protocol("invalid parent tool identity"));
            }
            Ok(Some(parent.as_str()))
        }
        Some(_) => Err(protocol("invalid parent tool identity")),
    }
}

/// The tool name this frame declares, from Claude's metadata or ACP `name`.
///
/// Either place is the provider's own name. A frame that carries both and
/// disagrees with itself is not one tool. A missing name is absence, not an
/// error: permission requests and later updates are allowed to omit it.
fn frame_tool_name(value: &Value) -> Result<Option<&str>, AgentError> {
    let meta = match value.pointer("/_meta/claudeCode/toolName") {
        None | Some(Value::Null) => None,
        Some(Value::String(name)) => Some(name.as_str()),
        Some(_) => return Err(protocol("invalid tool name")),
    };
    let declared = match value.get("name") {
        None | Some(Value::Null) => None,
        Some(Value::String(name)) => Some(name.as_str()),
        Some(_) => return Err(protocol("invalid tool name")),
    };
    match (meta, declared) {
        (Some(meta), Some(declared)) if meta != declared => Err(protocol("tool identity changed")),
        (Some(name), _) | (None, Some(name)) => Ok(Some(name)),
        (None, None) => Ok(None),
    }
}

/// What this frame supplies as tool input.
enum SuppliedInput<'a> {
    /// The field is absent or null. A later review may keep using the cache.
    Omitted,
    /// An object the cache may retain.
    Object(&'a Value),
    /// A value was supplied and it is not an object, so it is not the cached query.
    Unusable,
}

/// Whether this update says the call has finished.
///
/// `completed` and `failed` are the terminal ACP statuses. Any other status,
/// including one the frame omits, leaves the call active.
fn call_finished(value: &Value) -> bool {
    matches!(
        value.get("status").and_then(Value::as_str),
        Some("completed" | "failed")
    )
}

/// `rawInput` as the cache sees it. Null is absence, matching a permission
/// update. Any other non-object was supplied and must not stand in for the
/// previous query.
fn supplied_input(value: &Value) -> SuppliedInput<'_> {
    match value.get("rawInput") {
        None | Some(Value::Null) => SuppliedInput::Omitted,
        Some(input) if input.is_object() => SuppliedInput::Object(input),
        Some(_) => SuppliedInput::Unusable,
    }
}

/// What this frame does to the object input cached for its tool call.
enum CachedInput {
    /// The frame omitted an object. The previous cache stays.
    Unchanged,
    /// The frame carried an object that fit the retention budget.
    Replace(Box<str>),
    /// The frame supplied input that could not be retained: an object past
    /// the budget, or a value that is not an object. The previous cache is
    /// not this input and must not be offered in its place.
    Cleared,
}

/// Decide how `incoming` changes the input cached for `id`.
///
/// An omitted object leaves the cache alone. An object that fits replaces it.
/// An object that does not fit, and any supplied non-object, clears it: a
/// later sparse permission must not approve the previous query after the
/// provider's latest update carried a different value. The tool row itself
/// still succeeds, so a permission frame that carries the new object can be
/// reviewed from that frame. Bytes already cached for this call are available
/// to its replacement; other calls' input is not.
fn cache_input(
    names: &HashMap<String, ObservedTool>,
    id: &str,
    incoming: SuppliedInput<'_>,
) -> CachedInput {
    let incoming = match incoming {
        SuppliedInput::Omitted => return CachedInput::Unchanged,
        SuppliedInput::Unusable => return CachedInput::Cleared,
        SuppliedInput::Object(value) => value,
    };
    let previous = names
        .get(id)
        .and_then(ObservedTool::arguments_json)
        .map(str::len)
        .unwrap_or(0);
    let used = names
        .values()
        .map(|tool| tool.arguments_json().map(str::len).unwrap_or(0))
        .sum::<usize>();
    let used_without = used.saturating_sub(previous);
    if !json_fits(
        incoming,
        MAX_RETAINED_INPUT_BYTES.saturating_sub(used_without),
    ) {
        return CachedInput::Cleared;
    }
    match serde_json::to_string(incoming) {
        Ok(encoded) => CachedInput::Replace(encoded.into_boxed_str()),
        Err(_) => CachedInput::Cleared,
    }
}

/// What a permission request is asking to be allowed.
///
/// The request's `toolCall` is an update of a call this binding has already
/// observed. Its name is that observation. A request that names a different
/// tool, or that names a call never observed, is not a review. Its arguments
/// are the request's object `rawInput` when present, and otherwise the object
/// input already observed for the same call. A request that still has no object
/// input cannot be described to a host.
/// Apply a declined permission frame to a call this binding has already observed.
///
/// The review is declined before the shared runtime records the frame as a
/// tool update. A supplied non-object would otherwise leave the previous query
/// cached for a later sparse review. A call that was never observed is left
/// unobserved: this must not admit it.
pub(in crate::vendors::claude) fn note_declined_permission(
    request: &Value,
    names: &mut HashMap<String, ObservedTool>,
    parents: &mut ParentTools,
    mcp_prefixes: &[String],
) {
    let Some(tool) = request.get("toolCall") else {
        return;
    };
    let Ok(id) = identifier(tool, "toolCallId") else {
        return;
    };
    if !names.contains_key(id) {
        return;
    }
    let _ = tool_call(tool, names, parents, mcp_prefixes);
}

pub(in crate::vendors::claude) fn permission_input(
    request: &Value,
    names: &HashMap<String, ObservedTool>,
    mcp_prefixes: &[String],
) -> Result<ToolReviewInput, AgentError> {
    let tool = request
        .get("toolCall")
        .ok_or_else(|| protocol("missing permission tool"))?;
    let id = identifier(tool, "toolCallId")?;
    let name = match names.get(id) {
        Some(ObservedTool::Reviewable { name, .. }) => name.clone(),
        Some(ObservedTool::Declined) => {
            return Err(AgentError::Unsupported(
                "tool is outside the configured tool profile".into(),
            ))
        }
        None => return Err(protocol("permission has no observed tool")),
    };
    if let Some(claimed) = frame_tool_name(tool)? {
        if claimed != name {
            return Err(protocol("tool identity changed"));
        }
    }
    if !enabled_name(&name, mcp_prefixes) {
        return Err(AgentError::Unsupported(
            "tool is outside the configured tool profile".into(),
        ));
    }
    let arguments = match tool.get("rawInput") {
        Some(value) if value.is_object() => value.clone(),
        None | Some(Value::Null) => serde_json::from_str(
            names
                .get(id)
                .and_then(ObservedTool::arguments_json)
                .ok_or_else(|| protocol("missing tool input"))?,
        )
        .map_err(|_| protocol("invalid retained tool input"))?,
        _ => return Err(protocol("permission for an invalid or disabled tool")),
    };
    tool_input(&name, &arguments, mcp_prefixes)
}
#[allow(dead_code)]
pub(in crate::vendors::claude) fn tool_input(
    name: &str,
    value: &Value,
    mcp_prefixes: &[String],
) -> Result<ToolReviewInput, AgentError> {
    #[derive(Deserialize)]
    struct Read {
        file_path: String,
        offset: Option<u64>,
        limit: Option<u64>,
        pages: Option<String>,
    }
    #[derive(Deserialize)]
    struct Write {
        file_path: String,
        content: String,
    }
    #[derive(Deserialize)]
    struct Edit {
        file_path: String,
        old_string: String,
        new_string: String,
        #[serde(default)]
        replace_all: bool,
    }
    #[derive(Deserialize)]
    struct Glob {
        pattern: String,
        path: Option<String>,
    }
    #[derive(Deserialize)]
    struct Grep {
        pattern: String,
        path: Option<String>,
        glob: Option<String>,
        #[serde(rename = "type")]
        file_type: Option<String>,
        output_mode: Option<String>,
        #[serde(rename = "-B")]
        before: Option<u64>,
        #[serde(rename = "-A")]
        after: Option<u64>,
        #[serde(rename = "-C")]
        short_context: Option<u64>,
        context: Option<u64>,
        #[serde(rename = "-n")]
        line_numbers: Option<bool>,
        #[serde(rename = "-i")]
        ignore_case: Option<bool>,
        #[serde(rename = "-o")]
        only_matching: Option<bool>,
        multiline: Option<bool>,
        head_limit: Option<u64>,
        offset: Option<u64>,
    }
    fn parse<T: serde::de::DeserializeOwned>(value: &Value) -> Result<T, AgentError> {
        serde_json::from_value(value.clone()).map_err(|_| protocol("unsupported file-tool input"))
    }
    match name {
        "Read" => {
            let v: Read = parse(value)?;
            path(v.file_path)?;
        }
        "Write" => {
            let v: Write = parse(value)?;
            path(v.file_path)?;
        }
        "Edit" => {
            let v: Edit = parse(value)?;
            path(v.file_path)?;
        }
        "Glob" => {
            let v: Glob = parse(value)?;
            v.path.map(path).transpose()?;
        }
        "Grep" => {
            let v: Grep = parse(value)?;
            v.path.map(path).transpose()?;
            if matches!((v.context, v.short_context), (Some(a), Some(b)) if a != b) {
                return Err(protocol("conflicting search context fields"));
            }
        }
        _ if enabled_name(name, mcp_prefixes) && value.is_object() => {}
        _ => return Err(protocol("permission for an invalid or disabled tool")),
    }
    Ok(ToolReviewInput {
        name: name.into(),
        arguments_json: value.to_string(),
    })
}

#[cfg(test)]
#[path = "../../../../tests/acp/vendors/claude/tools/wire.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/acp/vendors/claude/tools/gen_ai.rs"]
mod gen_ai;
