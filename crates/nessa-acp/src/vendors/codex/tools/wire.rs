use crate::fields::{identifier, string};
use crate::json_rpc::{json_fits, protocol};
use crate::tools::wire::{tool_call as acp_tool_call, UNSUPPORTED_TOOL_CONTENT};
use nessa_agent_domain::agent_execution::tools::{
    McpTool, ToolCallUpdate, ToolContent, ToolStatus,
};
use nessa_agent_ports::agent_execution::agents::AgentError;
use nessa_agent_ports::agent_execution::mcp_servers::structured_result;
use nessa_agent_ports::agent_execution::tools::ToolReviewInput;
use serde_json::{json, Value};
use std::borrow::Cow;
use std::collections::{HashMap, VecDeque};

/// The most tool calls one execution keeps an identity for. Matches the Claude
/// profile's bound: with 256-byte identifiers and [`MAX_NAME_BYTES`] names, this
/// bounds the map's payload independently of incoming frame size.
const MAX_TOOLS: usize = 4096;

/// The longest provider tool name this profile will retain. Every Codex tool
/// name is far shorter; a longer one is a frame trying to choose how much memory
/// the adapter spends.
const MAX_NAME_BYTES: usize = 128;

/// The most streamed command output one tool call accumulates.
///
/// Codex sends terminal output as deltas, so between frames the transcript
/// exists nowhere but here — and [`MAX_TOOLS`] commands each printing without
/// stopping would otherwise grow this map until the process died. When a command
/// outruns the window the oldest bytes go, because what someone watching a
/// command run is reading is its most recent output, and because the completion
/// carries Codex's own aggregate and replaces this snapshot with it outright.
const MAX_STREAMED_OUTPUT_BYTES: usize = 1024 * 1024;

/// What one observed Codex tool call is known by.
///
/// Codex names some of its tool calls (`exec_command`, `view_image`, an MCP
/// tool) and identifies the rest only by ACP kind. Both are retained, because a
/// permission request arrives carrying neither reliably: a sparse MCP approval
/// carries a tool call identifier, a kind, and a status.
#[derive(Clone)]
pub(in crate::vendors::codex) struct ObservedTool {
    /// The provider's own tool name, when it gave one.
    name: Option<String>,
    /// The first ACP kind this tool call was seen with, already validated by the
    /// shared mapper. Later frames may restate it; a kind is display state the
    /// observation carries itself, so a change is not an identity change.
    kind: Option<String>,
    /// The command output streamed for this tool call so far.
    ///
    /// Accumulated rather than forwarded a delta at a time because
    /// [`ToolObservation::with_update`] replaces an observation's content
    /// instead of appending to it: a frame carrying one delta would retain that
    /// delta and lose every delta before it. Bounded by
    /// [`MAX_STREAMED_OUTPUT_BYTES`], and cleared when the completion's own
    /// aggregate arrives to take its place.
    ///
    /// [`ToolObservation::with_update`]: nessa_agent_domain::agent_execution::tools::ToolObservation::with_update
    output: String,
    /// Original action input, needed by sparse MCP approval requests.
    input: Option<Box<str>>,
    input_changed: bool,
    /// Whether a frame for this call carried Codex's MCP marker. Only the
    /// announcement does; the completion that carries the result does not
    /// (codex-acp 1.12.0 `index.js:25123-25130`), so it is remembered here.
    mcp: bool,
}

/// Execution-scoped provider observations and their retained input and output accounting.
#[derive(Clone, Default)]
pub(in crate::vendors::codex) struct ObservedTools {
    entries: HashMap<String, ObservedTool>,
    input_bytes: usize,
    output_bytes: usize,
    output_order: VecDeque<String>,
}
impl ObservedTools {
    pub(in crate::vendors::codex) fn clear(&mut self) {
        self.entries.clear();
        self.input_bytes = 0;
        self.output_bytes = 0;
        self.output_order.clear();
    }

    pub(in crate::vendors::codex) fn traced_name(&self, id: &str) -> Option<String> {
        let tool = self.entries.get(id)?;
        tool.name.clone().or_else(|| tool.kind.clone())
    }

    pub(in crate::vendors::codex) fn traced_arguments(&self, id: &str) -> Option<String> {
        self.entries
            .get(id)
            .and_then(|tool| tool.input.as_deref().map(str::to_owned))
    }
}

const MAX_RETAINED_INPUT_BYTES: usize = 1024 * 1024;
const MAX_RETAINED_OUTPUT_BYTES: usize = 4 * 1024 * 1024;

fn same_input(retained: &str, incoming: &Value) -> Result<(), AgentError> {
    let original: Value =
        serde_json::from_str(retained).map_err(|_| protocol("invalid retained tool input"))?;
    if original == *incoming || same_command(&original, incoming) {
        return Ok(());
    }
    Err(protocol("tool input changed"))
}

const COMMAND_ACCESS_FIELDS: [&str; 2] = ["additionalPermissions", "url"];

fn same_command(streamed: &Value, asked: &Value) -> bool {
    let (Some(streamed), Some(asked)) = (streamed.as_object(), asked.as_object()) else {
        return false;
    };
    let (Some(ran), Some(named)) = (
        streamed.get("command").and_then(Value::as_str),
        asked.get("command").and_then(Value::as_str),
    ) else {
        return false;
    };
    if ran != named && shell_body(ran) != Some(named) && !quotes(named, ran) {
        return false;
    }
    streamed
        .iter()
        .all(|(field, value)| field == "command" || asked.get(field) == Some(value))
        && asked.keys().all(|field| {
            streamed.contains_key(field) || COMMAND_ACCESS_FIELDS.contains(&field.as_str())
        })
}

fn quotes(named: &str, ran: &str) -> bool {
    let stripped = named.starts_with('\'') && named.ends_with('\'');
    (!stripped && shell_word(named).as_deref() == Some(ran))
        || shell_word(&format!("'{named}'")).as_deref() == Some(ran)
}

fn shell_word(word: &str) -> Option<String> {
    let mut text = String::with_capacity(word.len());
    let mut letters = word.chars();
    while let Some(letter) = letters.next() {
        match letter {
            '\'' => loop {
                match letters.next()? {
                    '\'' => break,
                    quoted => text.push(quoted),
                }
            },
            '"' => loop {
                match letters.next()? {
                    '"' => break,
                    '\\' => text.push(
                        letters
                            .next()
                            .filter(|escaped| matches!(escaped, '$' | '`' | '"' | '\\'))?,
                    ),
                    '$' | '`' => return None,
                    quoted => text.push(quoted),
                }
            },
            plain if plain.is_ascii_alphanumeric() || "+-./:@_,=".contains(plain) => {
                text.push(plain);
            }
            _ => return None,
        }
    }
    Some(text)
}

fn asked_as_run(retained: &str, asked: &Value) -> Result<Value, AgentError> {
    let mut asked = asked.clone();
    let original: Value =
        serde_json::from_str(retained).map_err(|_| protocol("invalid retained tool input"))?;
    let ran = original.get("command").and_then(Value::as_str);
    let named = asked.get("command").and_then(Value::as_str);
    if let (Some(ran), Some(named)) = (ran, named) {
        if ran != named && shell_body(ran) != Some(named) && quotes(named, ran) {
            asked["command"] = Value::from(ran);
        }
    }
    Ok(asked)
}

fn shell_body(command: &str) -> Option<&str> {
    let rest = without_shell(command)?;
    if rest.starts_with('\'') && rest.ends_with('\'') {
        Some(rest.get(1..rest.len() - 1).unwrap_or(""))
    } else {
        Some(rest)
    }
}

fn without_shell(command: &str) -> Option<&str> {
    let path = command.strip_prefix("/bin/").unwrap_or(command);
    let after_shell = ["bash", "zsh", "sh"]
        .iter()
        .find_map(|shell| path.strip_prefix(shell))?;
    let arguments = after_shell.trim_start();
    if arguments.len() == after_shell.len() {
        return None;
    }
    let Some(flags) = arguments.strip_prefix('-') else {
        return Some(arguments);
    };
    let end = flags
        .find(|letter| letter != 'l' && letter != 'c')
        .unwrap_or(flags.len());
    let after_flags = &flags[end..];
    let rest = after_flags.trim_start();
    if end > 0 && rest.len() < after_flags.len() {
        Some(rest)
    } else {
        Some(arguments)
    }
}

enum Input {
    Unchanged,
    First(Box<str>),
    Changed,
}

fn observed_input(value: &Value, retained: Option<&str>, used: usize) -> Result<Input, AgentError> {
    let input = match value.get("rawInput") {
        None | Some(Value::Null) => return Ok(Input::Unchanged),
        Some(input) if input.is_object() => input,
        Some(_) => return Err(protocol("invalid tool input")),
    };
    if let Some(retained) = retained {
        return Ok(match same_input(retained, input) {
            Ok(()) => Input::Unchanged,
            Err(_) => Input::Changed,
        });
    }
    if !json_fits(input, MAX_RETAINED_INPUT_BYTES - used) {
        return Err(protocol("tool input retention limit exceeded"));
    }
    let encoded = serde_json::to_string(input).map_err(|_| protocol("invalid tool input"))?;
    Ok(Input::First(encoded.into_boxed_str()))
}

/// The last `bytes` bytes of `text`, moved forward to the next character
/// boundary so what comes back is text Codex sent rather than the tail of a
/// character split down the middle.
fn tail(text: &str, bytes: usize) -> &str {
    if text.len() <= bytes {
        return text;
    }
    let mut start = text.len() - bytes;
    while !text.is_char_boundary(start) {
        start += 1;
    }
    &text[start..]
}

/// `output` with `delta` added, within [`MAX_STREAMED_OUTPUT_BYTES`].
fn accumulate(mut output: String, delta: &str) -> String {
    output.push_str(delta);
    if output.len() > MAX_STREAMED_OUTPUT_BYTES {
        let keep = tail(&output, MAX_STREAMED_OUTPUT_BYTES).len();
        output.drain(..output.len() - keep);
    }
    output
}

/// Whether a provider name is small enough and plain enough to keep.
///
/// Graphic ASCII rather than an allowlist of characters: Codex tool names are
/// its own (`exec_command`), its MCP namespacing (`mcp.nessa.shell`), and names
/// the model's tool registry supplies. What matters here is that a name is a
/// name — bounded, printable, and on one line — not that it matches a shape this
/// repository invented.
fn bounded_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= MAX_NAME_BYTES && name.bytes().all(|b| b.is_ascii_graphic())
}

/// The provider tool name on this frame, when it declared one.
fn declared_name(value: &Value) -> Result<Option<&str>, AgentError> {
    match value.get("name") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(name)) if bounded_name(name) => Ok(Some(name)),
        Some(Value::String(_)) => Err(AgentError::Unsupported(
            "tool name is not a reviewable identity".into(),
        )),
        Some(_) => Err(protocol("invalid tool name")),
    }
}

/// A non-empty string at `field` inside `parent`, or nothing when the field is
/// absent. A present field of the wrong type is a protocol error rather than a
/// silent absence: dropping output because it arrived in an unexpected shape is
/// exactly the evidence loss this adapter exists to prevent.
fn optional_text<'a>(
    value: &'a Value,
    parent: &str,
    field: &str,
) -> Result<Option<&'a str>, AgentError> {
    let Some(parent) = value.get(parent) else {
        return Ok(None);
    };
    match parent.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) if text.is_empty() => Ok(None),
        Some(Value::String(text)) => Ok(Some(text)),
        Some(_) => Err(protocol("invalid tool output")),
    }
}

/// Output Codex streamed for this tool call, in whichever of the two shapes the
/// negotiated terminal output mode uses.
fn streamed_output(value: &Value) -> Result<Option<&str>, AgentError> {
    let Some(meta) = value.get("_meta") else {
        return Ok(None);
    };
    for source in ["terminal_output", "terminal_output_delta"] {
        if let Some(text) = optional_text(meta, source, "data")? {
            return Ok(Some(text));
        }
    }
    Ok(None)
}

/// A text content entry carrying `text`, in the shape the shared mapper reads.
fn text_content(text: &str) -> Value {
    json!({"type":"content","content":{"type":"text","text":text}})
}

/// Rewrite one Codex tool frame into the content vocabulary the shared mapper
/// reads, without losing what it carried.
///
/// Three things are Codex's own and have no shared shape:
///
/// - **Terminal content.** Codex points at a terminal for every shell command it
///   runs. Nessa declares no terminal capability, so that identifier addresses
///   nothing it can read. The output itself arrives separately, and is carried
///   here as text rather than left behind with the pointer.
/// - **Resource links.** Carried as their URI, which is the whole of what the
///   link said.
/// - **Command output.** Streamed in `_meta` as deltas, and repeated whole in
///   the completion's `rawOutput`. An observation's content is replaced by each
///   update rather than added to, so what a delta frame carries is everything
///   streamed so far and not the delta alone; the completion's aggregate then
///   replaces that in turn. Output is shown once and never dropped.
///
/// The frame is borrowed unchanged when none of that applies.
///
/// `streamed` is what this tool call has accumulated up to now. The second
/// element of the result is what it should accumulate instead, or `None` when
/// this frame carried no output — and it is deliberately returned rather than
/// written, so a frame the shared mapper goes on to reject cannot leave the
/// accumulator holding output no observation ever received.
fn normalize<'a>(
    value: &'a Value,
    streamed: &str,
) -> Result<(Cow<'a, Value>, Option<String>), AgentError> {
    let existing = match value.get("content") {
        None | Some(Value::Null) => &[][..],
        Some(content) => content
            .as_array()
            .ok_or_else(|| protocol("invalid tool content"))?,
    };
    let mut content = Vec::with_capacity(existing.len());
    let mut rewritten = false;
    for item in existing {
        match item.get("type").and_then(Value::as_str) {
            Some("terminal") => {
                identifier(item, "terminalId")?;
                rewritten = true;
            }
            Some("diff") => content.push(item.clone()),
            Some("content") => {
                let block = item
                    .get("content")
                    .ok_or_else(|| protocol("missing tool content block"))?;
                match block.get("type").and_then(Value::as_str) {
                    Some("text") => content.push(item.clone()),
                    Some("resource_link") => {
                        content.push(text_content(string(block, "uri")?));
                        rewritten = true;
                    }
                    _ => content.push(item.clone()),
                }
            }
            _ => content.push(item.clone()),
        }
    }
    let mut accumulated = None;
    if let Some(delta) = streamed_output(value)? {
        let whole = accumulate(streamed.to_owned(), delta);
        content.push(text_content(&whole));
        accumulated = Some(whole);
        rewritten = true;
    } else if let Some(text) = optional_text(value, "rawOutput", "formatted_output")? {
        content.push(text_content(text));
        accumulated = Some(String::new());
        rewritten = true;
    }
    if !rewritten {
        return Ok((Cow::Borrowed(value), accumulated));
    }
    let mut frame = value.clone();
    let object = frame
        .as_object_mut()
        .ok_or_else(|| protocol("invalid tool call"))?;
    if content.is_empty() {
        object.remove("content");
    } else {
        object.insert("content".into(), Value::Array(content));
    }
    Ok((Cow::Owned(frame), accumulated))
}

/// Whether Codex marked this frame as an MCP tool call (`_meta.is_mcp_tool_call`).
/// A call is an MCP call when any of its frames was: see [`ObservedTool::mcp`].
fn is_mcp_call(value: &Value) -> bool {
    value.pointer("/_meta/is_mcp_tool_call") == Some(&Value::Bool(true))
}

/// The MCP server and tool an MCP call frame names, from `rawInput`.
///
/// Codex puts them there exactly (`{server, tool, arguments}`); its title
/// joins them with dots, which a server or tool name may also hold, so it is
/// never split. A frame without them, or with names the domain will not keep,
/// leaves the call without an identity rather than refusing it: the call and
/// its result are still shown.
fn mcp_tool(value: &Value, mcp: bool) -> Option<McpTool> {
    if !mcp {
        return None;
    }
    let input = value.get("rawInput")?;
    let server = input.get("server")?.as_str()?;
    let tool = input.get("tool")?.as_str()?;
    McpTool::new(server, tool).ok()
}

/// One MCP content block from a Codex MCP result, as observed content.
///
/// Text is kept as text; a resource link as its URI, which is the whole of
/// what it said; an embedded resource as its text. A block Nessa cannot show —
/// an image, audio, a binary resource, a type it does not know — becomes the
/// shared placeholder, so the result says something was there.
fn mcp_block(block: &Value) -> Result<ToolContent, AgentError> {
    let kind = block
        .get("type")
        .and_then(Value::as_str)
        .ok_or_else(|| protocol("invalid MCP result content type"))?;
    Ok(match kind {
        "text" => ToolContent::text(exact_text(block, "text")?),
        "resource_link" => ToolContent::text(string(block, "uri")?),
        "resource" => match block
            .get("resource")
            .ok_or_else(|| protocol("missing MCP resource"))?
            .get("text")
        {
            Some(Value::String(text)) => ToolContent::text(text.as_str()),
            None | Some(Value::Null) => ToolContent::text(UNSUPPORTED_TOOL_CONTENT),
            Some(_) => return Err(protocol("invalid MCP resource text")),
        },
        _ => ToolContent::text(UNSUPPORTED_TOOL_CONTENT),
    })
}

/// The string at `field`, exactly, empty included: an MCP tool may return
/// empty text, and that is a result, not a malformed frame.
fn exact_text<'a>(value: &'a Value, field: &str) -> Result<&'a str, AgentError> {
    value
        .get(field)
        .and_then(Value::as_str)
        .ok_or_else(|| protocol("invalid MCP result text"))
}

/// What a completed Codex MCP call returned, as observed content: its content
/// blocks, then its structured result, or its error.
///
/// Codex sends an MCP result nowhere but `rawOutput` —
/// `{result: {content, structuredContent, _meta} | null, error: {message} |
/// null}` — and no ACP content at all, so without this a finished MCP call
/// showed nothing. `None` for a frame that is not an MCP call or carries no
/// output yet, which leaves the observed content as it was. The result's
/// `_meta` is not kept: nothing reads it yet.
fn mcp_result(value: &Value, mcp: bool) -> Result<Option<Vec<ToolContent>>, AgentError> {
    if !mcp {
        return Ok(None);
    }
    let output = match value.get("rawOutput") {
        None | Some(Value::Null) => return Ok(None),
        Some(output) if output.is_object() => output,
        Some(_) => return Err(protocol("invalid MCP tool output")),
    };
    let mut content = Vec::new();
    match output.get("result") {
        None | Some(Value::Null) => {}
        Some(result) if result.is_object() => {
            match result.get("content") {
                None | Some(Value::Null) => {}
                Some(Value::Array(blocks)) => {
                    for block in blocks {
                        content.push(mcp_block(block)?);
                    }
                }
                Some(_) => return Err(protocol("invalid MCP result content")),
            }
            match result.get("structuredContent") {
                None | Some(Value::Null) => {}
                Some(structured) => content.push(
                    structured_result(structured).map_err(|error| protocol(&error.to_string()))?,
                ),
            }
        }
        Some(_) => return Err(protocol("invalid MCP result")),
    }
    match output.get("error") {
        None | Some(Value::Null) => {}
        Some(error) => content.push(ToolContent::text(exact_text(error, "message")?)),
    }
    Ok(Some(content))
}

pub(in crate::vendors::codex) fn tool_call(
    value: &Value,
    tools: &mut ObservedTools,
) -> Result<ToolCallUpdate, AgentError> {
    let id = identifier(value, "toolCallId")?.to_owned();
    if !tools.entries.contains_key(&id) && tools.entries.len() >= MAX_TOOLS {
        return Err(protocol("tool count limit exceeded"));
    }
    let retained = tools
        .entries
        .get(&id)
        .and_then(|tool| tool.input.as_deref());
    let (input, input_changed) = match observed_input(value, retained, tools.input_bytes)? {
        Input::Unchanged => (None, false),
        Input::First(input) => (Some(input), false),
        Input::Changed => (None, true),
    };
    let added_bytes = input.as_ref().map_or(0, |input| input.len());
    let streamed = tools
        .entries
        .get(&id)
        .map_or("", |tool| tool.output.as_str());
    let previous_output_bytes = streamed.len();
    let (frame, accumulated) = normalize(value, streamed)?;
    let mut update = acp_tool_call(frame.as_ref())?;
    let mcp = is_mcp_call(value) || tools.entries.get(&id).is_some_and(|tool| tool.mcp);
    if let Some(result) = mcp_result(value, mcp)? {
        let mut content = update.content().clone().unwrap_or_default();
        content.extend(result);
        update = update.with_content(content);
    }
    if let Some(tool) = mcp_tool(value, mcp) {
        update = update.with_mcp_tool(tool);
    }
    let name = declared_name(value)?;
    let kind = value.get("kind").and_then(Value::as_str);
    let finished = matches!(
        update.status(),
        Some(ToolStatus::Completed | ToolStatus::Failed)
    );
    let next_output = if finished {
        Some(String::new())
    } else {
        accumulated
    };
    let next_output_bytes = next_output
        .as_ref()
        .map_or(previous_output_bytes, String::len);
    let mut next_total_output_bytes = tools
        .output_bytes
        .saturating_sub(previous_output_bytes)
        .saturating_add(next_output_bytes);
    match tools.entries.get_mut(&id) {
        Some(tool) => {
            match (&tool.name, name) {
                (Some(retained), Some(name)) if retained != name => {
                    return Err(protocol("tool identity changed"))
                }
                (None, Some(name)) => tool.name = Some(name.to_owned()),
                _ => {}
            }
            if tool.kind.is_none() {
                tool.kind = kind.map(str::to_owned);
            }
            tool.mcp = mcp;
            if let Some(input) = input {
                tool.input = Some(input);
            }
            tool.input_changed |= input_changed;
            if let Some(output) = next_output {
                tool.output = output;
            }
        }
        None => {
            tools.entries.insert(
                id.clone(),
                ObservedTool {
                    name: name.map(str::to_owned),
                    kind: kind.map(str::to_owned),
                    output: next_output.unwrap_or_default(),
                    input,
                    input_changed,
                    mcp,
                },
            );
        }
    }
    if next_output_bytes == 0 && previous_output_bytes > 0 {
        if let Some(pos) = tools.output_order.iter().position(|entry| entry == &id) {
            tools.output_order.remove(pos);
        }
    } else if next_output_bytes > 0 && previous_output_bytes == 0 {
        tools.output_order.push_back(id);
    }
    while next_total_output_bytes > MAX_RETAINED_OUTPUT_BYTES {
        let excess = next_total_output_bytes - MAX_RETAINED_OUTPUT_BYTES;
        let Some(oldest_id) = tools.output_order.front().cloned() else {
            break;
        };
        let mut drained = false;
        if let Some(entry) = tools.entries.get_mut(&oldest_id) {
            if entry.output.is_empty() {
                drained = true;
            } else if entry.output.len() <= excess {
                next_total_output_bytes =
                    next_total_output_bytes.saturating_sub(entry.output.len());
                entry.output.clear();
                drained = true;
            } else {
                let mut drop_to = excess;
                while drop_to < entry.output.len() && !entry.output.is_char_boundary(drop_to) {
                    drop_to += 1;
                }
                entry.output.drain(..drop_to);
                next_total_output_bytes = next_total_output_bytes.saturating_sub(drop_to);
                if entry.output.is_empty() {
                    drained = true;
                }
            }
        } else {
            drained = true;
        }
        if drained {
            tools.output_order.pop_front();
        }
    }
    tools.input_bytes += added_bytes;
    tools.output_bytes = next_total_output_bytes;
    Ok(update)
}

/// Whether the review names one tool, rather than only an ACP kind.
///
/// A kind such as `execute` is every shell command. A project rule needs the
/// harness's own tool name (`exec_command`, an MCP tool). The kind remains
/// the review's name when nothing more specific was given.
pub(in crate::vendors::codex) fn names_a_tool(request: &Value, tools: &ObservedTools) -> bool {
    let Some(tool) = request.get("toolCall") else {
        return false;
    };
    let Ok(id) = identifier(tool, "toolCallId") else {
        return false;
    };
    if tools
        .entries
        .get(id)
        .and_then(|tool| tool.name.as_deref())
        .is_some()
    {
        return true;
    }
    matches!(declared_name(tool), Ok(Some(_)))
}

/// What the host is being asked to authorize, named as precisely as Codex named
/// it: its own tool name when it gave one, and the kind of action otherwise.
fn review_name(tool: &Value, observed: Option<&ObservedTool>) -> Result<String, AgentError> {
    if let Some(name) = observed.and_then(|tool| tool.name.as_deref()) {
        return Ok(name.to_owned());
    }
    if let Some(name) = declared_name(tool)? {
        return Ok(name.to_owned());
    }
    match tool.get("kind") {
        Some(Value::String(kind)) if bounded_name(kind) => Ok(kind.clone()),
        None | Some(Value::Null) => observed
            .and_then(|tool| tool.kind.clone())
            .ok_or_else(|| protocol("permission request names no tool")),
        Some(_) => Err(protocol("invalid tool kind")),
    }
}

pub(in crate::vendors::codex) fn permission_input(
    request: &Value,
    tools: &ObservedTools,
) -> Result<ToolReviewInput, AgentError> {
    let tool = request
        .get("toolCall")
        .ok_or_else(|| protocol("missing permission tool"))?;
    let id = identifier(tool, "toolCallId")?;
    let name = review_name(tool, tools.entries.get(id))?;
    let observed = tools.entries.get(id);
    let retained = observed.and_then(|tool| tool.input.as_deref());
    let arguments_json = match tool.get("rawInput") {
        Some(arguments) if arguments.is_object() => match retained {
            Some(retained) => {
                same_input(retained, arguments)?;
                asked_as_run(retained, arguments)?.to_string()
            }
            None => arguments.to_string(),
        },
        None | Some(Value::Null) => {
            if observed.is_some_and(|tool| tool.input_changed) {
                return Err(protocol("tool input changed"));
            }
            if let Some(retained) = retained {
                retained.to_owned()
            } else if tool.get("kind").and_then(Value::as_str) == Some("edit") {
                let update = acp_tool_call(tool)?;
                if update.locations().as_ref().is_none_or(Vec::is_empty) {
                    return Err(protocol("file approval carries no locations"));
                }
                json!({"toolCall":tool,"metadata":request.get("_meta")}).to_string()
            } else {
                return Err(protocol("permission request carries no reviewable input"));
            }
        }
        _ => return Err(protocol("invalid tool input")),
    };
    Ok(ToolReviewInput {
        name,
        arguments_json,
    })
}

#[cfg(test)]
#[path = "../../../../tests/acp/vendors/codex/tools/wire.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/acp/vendors/codex/tools/gen_ai.rs"]
mod gen_ai;
