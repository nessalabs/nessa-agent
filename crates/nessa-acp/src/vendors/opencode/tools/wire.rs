use crate::fields::identifier;
use crate::json_rpc::protocol;
use crate::tools::wire::tool_call as acp_tool_call;
use nessa_agent_domain::agent_execution::tools::ToolCallUpdate;
use nessa_agent_ports::agent_execution::agents::AgentError;
use nessa_agent_ports::agent_execution::tools::ToolReviewInput;
use serde_json::Value;
use std::collections::HashMap;

/// The most tool calls one execution keeps an identity for.
///
/// The same bound the other profiles use. With 256-byte identifiers and the
/// protocol's ten kinds — the only two things this map holds — it bounds the
/// payload independently of how large the frames arriving are, so a provider
/// that keeps announcing tool calls cannot decide how much memory the adapter
/// spends.
const MAX_TOOLS: usize = 4096;

/// What one observed Opencode tool call is known by.
///
/// The ACP kind, and deliberately not the title.
///
/// A title is display text. Opencode composes it for a person to read, and it
/// can be derived from arguments the model supplied, so it is neither bounded
/// nor guaranteed to be on one line, and nothing makes it agree with `rawInput`
/// — "Read config" is a legal title on a request to edit something. It is also
/// what `ToolReviewInput::name` becomes, which is the label a person approves
/// under and the identity the audit record keeps. An approval is worth what its
/// record is worth, so the name has to be something the provider cannot choose
/// the meaning of.
///
/// The kind is: the protocol defines ten of them, the shared mapper refuses
/// anything else before this profile sees it, and it says what class of action
/// is being asked for. What the action is *on* is in `rawInput`, which
/// [`permission_input`] requires. Between the two, a review has a trustworthy
/// identity and the whole of the arguments, which is what the title was being
/// asked to stand in for.
///
/// Retained rather than read from the request, because a permission request can
/// arrive naming nothing but the tool call it belongs to.
///
/// [`permission_input`] read the title for one case and no longer does. Why
/// that case cannot be rescued is documented there, and it is the rule above
/// holding rather than bending.
#[derive(Clone)]
pub(in crate::vendors::opencode) struct ObservedTool {
    kind: Option<String>,
}

/// The ACP kind that says nothing.
///
/// One of the protocol's ten, so the shared mapper accepts it, and the one
/// Opencode maps everything it has no case for to. See [`permission_input`].
const UNINFORMATIVE_KIND: &str = "other";

/// What a request to leave the workspace is reviewed as: Opencode's own name
/// for the permission.
const OUTSIDE: &str = "external_directory";

/// Whether these are the arguments of Opencode's `external_directory` ask: the
/// parent folder of the file a file tool names, or the folders a command
/// touches.
fn leaves_workspace(arguments: &Value) -> bool {
    arguments.get("parentDir").is_some_and(Value::is_string)
        || arguments.get("directories").is_some_and(Value::is_array)
}

/// The ACP kind on this frame, as a string, once the shared mapper has accepted
/// it. Safe to keep only in that order: `acp_tool_call` has already refused
/// anything outside the protocol's ten, so what is read back here is one of
/// them and not arbitrary provider text.
fn accepted_kind(value: &Value) -> Option<String> {
    value.get("kind").and_then(Value::as_str).map(str::to_owned)
}

/// Read a tool call frame, remembering what it was.
///
/// The reading itself is the shared one: Opencode reports tool calls in the
/// protocol's own shape, with no extension of its own to interpret. What is
/// added is the retention, which is
/// what makes a later permission request answerable.
impl ObservedTool {
    pub(in crate::vendors::opencode) fn traced_name(&self) -> Option<String> {
        self.kind.clone()
    }
}

pub(in crate::vendors::opencode) fn tool_call(
    value: &Value,
    tools: &mut HashMap<String, ObservedTool>,
) -> Result<ToolCallUpdate, AgentError> {
    let mut update = acp_tool_call(value)?;
    let id = identifier(value, "toolCallId")?;
    let kind = accepted_kind(value);
    let derived_name = |kind: Option<&str>, raw_input: Option<&Value>| -> Option<String> {
        match (kind, raw_input) {
            (Some("other"), Some(arguments)) if leaves_workspace(arguments) => {
                Some("external_directory".to_owned())
            }
            (Some(kind), _) => Some(kind.to_owned()),
            _ => None,
        }
    };
    if let Some(observed) = tools.get_mut(id) {
        if kind.is_some() {
            observed.kind = kind;
        }
        if let Some(name) = derived_name(observed.kind.as_deref(), value.get("rawInput")) {
            update = update.with_tool_name(name);
        }
        return Ok(update);
    }
    if let Some(name) = derived_name(kind.as_deref(), value.get("rawInput")) {
        update = update.with_tool_name(name);
    }
    if tools.len() >= MAX_TOOLS {
        return Err(protocol("too many tool calls in one execution"));
    }
    tools.insert(id.to_owned(), ObservedTool { kind });
    Ok(update)
}

/// What a permission request is asking to be allowed.
///
/// Opencode asks with the tool call itself, so its arguments are read from
/// `rawInput`. A request carrying no arguments, or an empty object, is refused
/// rather than reviewed on a label alone: a decision recorded against "Edit"
/// with nothing saying what would be edited is not a reviewed decision, and the
/// audit would carry it as though it were. Opencode 1.19.6 sends the command
/// for `bash`, the path and the diff for an edit, the address for `webfetch`,
/// and `{"server", "uri"}` for one MCP resource. It sends `{}` for a file read,
/// for a listing of every MCP server's resources, and for every MCP tool.
///
/// The name is the request's own kind, or the one the announcement gave. A
/// request whose kind is `other`, or which names no kind at all, is refused
/// rather than reviewed under something that is not an identity, with one
/// exception below.
///
/// `other` is what Opencode maps every permission category it has no case for
/// to: `skill`, `lsp`, `todowrite`, `question`, `websearch`,
/// `external_directory`, and every MCP tool. An approval recorded as `other`
/// says a thing was approved and nothing about which thing.
///
/// The title cannot stand in. On a *permission* request upstream builds it from
/// the permission key for most of the `other` set, which would be a real
/// identity, and out of the model's own arguments for two of them:
/// `websearch` from the query, `external_directory` from the command or target
/// path. Nothing on the frame says which of the two happened, so a name read
/// from it could be one the model chose the meaning of.
///
/// `external_directory` is the exception because Opencode itself writes the
/// folders it is about to leave the workspace for into `rawInput`
/// ([`leaves_workspace`]), and no other category carries those fields. It comes
/// before the ask for the tool itself, under the same tool call.
pub(in crate::vendors::opencode) fn permission_input(
    request: &Value,
    tools: &HashMap<String, ObservedTool>,
) -> Result<ToolReviewInput, AgentError> {
    let tool = request
        .get("toolCall")
        .ok_or_else(|| protocol("missing permission tool"))?;
    let id = identifier(tool, "toolCallId")?;
    let arguments = tool
        .get("rawInput")
        .filter(|arguments| {
            arguments
                .as_object()
                .is_some_and(|fields| !fields.is_empty())
        })
        .ok_or_else(|| protocol("permission request carries no reviewable input"))?;
    acp_tool_call(tool)?;
    let name = accepted_kind(tool)
        .or_else(|| tools.get(id).and_then(|observed| observed.kind.clone()))
        .and_then(|kind| match kind.as_str() {
            UNINFORMATIVE_KIND => leaves_workspace(arguments).then(|| OUTSIDE.to_owned()),
            _ => Some(kind),
        })
        .ok_or_else(|| protocol("permission request names no reviewable tool"))?;
    Ok(ToolReviewInput {
        name,
        arguments_json: arguments.to_string(),
    })
}

#[cfg(test)]
#[path = "../../../../tests/acp/vendors/opencode/tools/wire.rs"]
mod tests;
