//! A Drive grant's turn calls only the tools its grant's policy allows
//! (slice J4 of #707). `docs/design/read-grants.md` holds the rules and the
//! state table its tests are written from.
//!
//! A turn names the grant it was started under and the revision admitted
//! (`Initiation`); the grant journal says what that revision's policy was
//! ([`ShareGrants::policy_at`]). Admission reads it once and keeps it for the
//! conversation in [`AdmittedPolicies`]. The turn proceeds only while
//! [`ShareGrants::hold_revision`] still finds that grant at that revision
//! (row J31), and it is saved as checked. The hold is that grant, not every
//! conversation. A native steer drops it after the save and compares the
//! revision again before the provider is asked. Every tool call of that turn is
//! then asked of [`ToolPolicyEvaluator`]:
//!
//! - a call the agent asks permission for, by [`DriveToolHook`] before a
//!   person is asked;
//! - the gateway's own `run`, `artifacts_publish` and `artifacts_fetch`, by
//!   the gateway before it runs them ([`decision`]). Each of these decisions,
//!   allowed or refused, is committed to [`DriveToolAudit`] first; a decision
//!   that could not be recorded refuses the call.
//!
//! ```text
//! send ─▶ admit: Claude or Codex, Ask mode, no native hooks, policy_at(rev)
//!           │                                     └─▶ AdmittedPolicies
//!           ▼
//!         hold_revision(rev) ─ this grant still at that revision? ─ else revoked
//!           ▼
//!         save the turn as checked
//!           │  native steer: drop the hold, compare the revision, then inject
//!           ▼
//!         drop the hold once the turn is saved (queued) or the compare returns
//!           ▼
//! turn ─▶ review hook ─────────▶ refusal(initiation, call) ─▶ Cedar
//! turn ─▶ run / publish / fetch ─▶ decision(initiation, call) ─▶ Cedar
//!                                        └─▶ DriveToolAudit, then answer
//! ```
//!
//! Only a call the agent asks about is a call this checks. In Ask mode
//! Claude reads files and Codex runs commands inside its read-only, offline
//! sandbox without asking: no policy takes those away, and a deny pattern
//! naming a read tool does not stop them.
//!
//! The owner's turns are never checked here, and a missing or unreadable
//! policy refuses the call: nothing stands in for an answer the grant journal
//! could not give.

use super::directory_grants::{
    DirectoryAccess, DirectoryApproval, DirectoryCall, DirectoryCommand, DirectoryOperation,
};
use super::share_grants::ShareGrants;
use super::tool_policy::{ToolDecision, ToolInitiator, ToolPolicyEvaluator};
use super::ConversationFuture;
use crate::domain::{DirectorySubject, DirectorySubjectKind};
use crate::domain::{ToolCall, ToolPolicy, ToolSource};
use nessa_agent_domain::agent_execution::executions::{ExecutionOutcome, Initiation, Initiator};
use nessa_agent_domain::agent_execution::permissions::RefusalOutcome;
use nessa_agent_engine::agent_execution::hooks::{
    InvocationContext, InvocationHook, InvocationObservationWindow, ProposedToolCall, ToolVerdict,
};
use nessa_agent_ports::agent_execution::agents::AgentError;
use nessa_agent_ports::agent_execution::executions::ExecutionUpdate;
use nessa_agent_ports::agent_execution::hooks::HookError;
use nessa_conversation_core::ConversationId;
use nessa_types::agents::AgentId;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, OnceLock};

/// What checks a Drive grant's tools: the grant journal, the evaluator, and
/// where the gateway's own tool decisions are recorded. Composition binds it
/// once; a gateway that has not admits no Drive turn.
pub struct DriveTools {
    pub grants: Arc<dyn ShareGrants>,
    pub evaluator: Arc<dyn ToolPolicyEvaluator>,
    pub audit: Arc<dyn DriveToolAudit>,
}

/// Under what a turn's tool call was decided: the Drive grant that started
/// the turn and the revision of its policy, or a share of the chat with the
/// person who started it (phase 8B), asked again for this call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DriveAuthority {
    Grant { grant: String, revision: u64 },
    Share,
}

/// Immutable evidence of one decision on a tool call of a turn a Drive grant
/// or a share started, committed before the call is answered or run.
///
/// `allowed` with its `rules` is what the policy said; `reason` is why a
/// refused call was refused, which names an unavailable policy when there
/// were no rules to name. The sink assigns the observation time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DriveToolAuditRecord {
    pub conversation_id: ConversationId,
    /// The turn the call was made in, when the decision knows it.
    pub turn: Option<String>,
    /// The tool call's identity.
    pub call: String,
    /// The person who started the turn, and from where.
    pub initiator_principal_id: String,
    pub initiator_surface_id: String,
    pub authority: DriveAuthority,
    pub tool: String,
    pub allowed: bool,
    pub rules: Vec<String>,
    pub reason: Option<String>,
}

/// Commits a gateway tool decision of a Drive turn. Records are idempotent by
/// conversation, call, tool and outcome: the same decision repeated is
/// acknowledged again, a contradicting one refused. An unavailable sink
/// refuses the call.
pub trait DriveToolAudit: Send + Sync {
    fn record(&self, record: DriveToolAuditRecord) -> ConversationFuture<'_, ()>;
}

/// What the policy of the Drive grant that started a turn said about one
/// call: whether it is allowed, the deciding policy ids, and why not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DriveDecision {
    pub grant: String,
    pub revision: u64,
    pub rules: Vec<String>,
    /// `None` when the call is allowed.
    pub refusal: Option<String>,
}

/// The tool source of a conversation's agent, or `None` for an agent whose
/// calls are not all asked about: an agent that runs the tools it trusts
/// without asking could have only some of its calls judged.
pub fn checked_source(agent: AgentId) -> Option<ToolSource> {
    ToolSource::of(agent)
}

/// The most policies one conversation keeps for its admitted Drive turns.
/// A conversation holds at most eight Drive grants, and a policy is let go
/// of only once this many others were admitted since it last was; a turn
/// still needing it has its calls refused, never allowed.
pub const MAX_ADMITTED_POLICIES: usize = 64;

/// The tool policies of the Drive turns one conversation admitted, by grant
/// and revision. A revision's policy never changes, so a kept copy cannot
/// drift from the journal it was read from.
#[derive(Default)]
pub struct AdmittedPolicies {
    held: Mutex<VecDeque<(String, u64, ToolPolicy)>>,
}

impl AdmittedPolicies {
    /// Keep `policy` as `grant`'s at `revision`, as the one most recently
    /// admitted, letting go of the least recently admitted past
    /// [`MAX_ADMITTED_POLICIES`].
    pub fn admit(&self, grant: &str, revision: u64, policy: ToolPolicy) {
        let mut held = self
            .held
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        held.retain(|(kept, kept_revision, _)| !(kept == grant && *kept_revision == revision));
        if held.len() == MAX_ADMITTED_POLICIES {
            held.pop_front();
        }
        held.push_back((grant.to_owned(), revision, policy));
    }

    pub fn policy(&self, grant: &str, revision: u64) -> Option<ToolPolicy> {
        let held = self
            .held
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        held.iter()
            .find(|(kept, kept_revision, _)| kept == grant && *kept_revision == revision)
            .map(|(_, _, policy)| policy.clone())
    }
}

/// What the policy of the Drive grant that started `initiation` says about
/// `call`, or `None` for the owner's turns, which are not checked. A grant's
/// call is refused when no Drive tools are bound, its policy was not kept,
/// the policy could not be evaluated, or the policy refuses it; the reason
/// names the grant, its revision, the tool and the deciding policy ids.
pub fn decision(
    drive: &OnceLock<DriveTools>,
    admitted: &AdmittedPolicies,
    initiation: &Initiation,
    call: ToolCall<'_>,
) -> Option<DriveDecision> {
    let grant = match initiation.initiator() {
        Initiator::Grant(grant) => grant,
        // A shared person's calls are asked of the share, by the hook
        // (`SharedCalls`), never of a grant's policy.
        Initiator::Owner | Initiator::Shared(_) | Initiator::Agent(_) => return None,
    };
    let (name, revision) = (grant.grant(), grant.policy_revision());
    let decided = |rules: Vec<String>, refusal: Option<String>| {
        Some(DriveDecision {
            grant: name.to_owned(),
            revision,
            rules,
            refusal,
        })
    };
    let unavailable = || {
        decided(
            Vec::new(),
            Some(format!(
                "the tool policy of Drive grant {name:?} at revision {revision} is unavailable, so {:?} is refused",
                call.name()
            )),
        )
    };
    let Some(drive) = drive.get() else {
        return unavailable();
    };
    let Some(policy) = admitted.policy(name, revision) else {
        return unavailable();
    };
    let initiator = ToolInitiator::Grant {
        grant: name,
        policy: &policy,
    };
    match drive.evaluator.evaluate(initiator, call) {
        Ok(ToolDecision::Allow { rules }) => decided(rules, None),
        Ok(ToolDecision::Refuse { rules }) => {
            let reason = format!(
                "Drive grant {name:?} at revision {revision} does not allow {:?} (rules: {})",
                call.name(),
                if rules.is_empty() {
                    "none allows it".to_owned()
                } else {
                    rules.join(", ")
                }
            );
            decided(rules, Some(reason))
        }
        Err(_) => unavailable(),
    }
}

/// Why `call` may not run for a turn started as `initiation`, or `None` when
/// it may: [`decision`]'s refusal.
pub fn refusal(
    drive: &OnceLock<DriveTools>,
    admitted: &AdmittedPolicies,
    initiation: &Initiation,
    call: ToolCall<'_>,
) -> Option<String> {
    decision(drive, admitted, initiation, call).and_then(|decided| decided.refusal)
}

pub fn helper_tool_call<'a>(source: ToolSource, raw_name: &'a str) -> ToolCall<'a> {
    let (server, tool) = mcp_tool(raw_name);
    if server == Some(DIRECTORY_TOOL_SERVER) {
        ToolCall::new(ToolSource::Gateway, tool)
    } else {
        ToolCall::new(source, raw_name)
    }
}

pub fn helper_refusal(drive: &OnceLock<DriveTools>, call: ToolCall<'_>) -> Option<String> {
    let Some(drive) = drive.get() else {
        return Some(format!(
            "the decision helper tool policy is unavailable, so {:?} is refused",
            call.name()
        ));
    };
    match drive.evaluator.evaluate(ToolInitiator::Helper, call) {
        Ok(ToolDecision::Allow { .. }) => None,
        Ok(ToolDecision::Refuse { rules }) => Some(format!(
            "the decision helper does not allow {:?} (rules: {})",
            call.name(),
            if rules.is_empty() {
                "none allows it".to_owned()
            } else {
                rules.join(", ")
            }
        )),
        Err(_) => Some(format!(
            "the decision helper tool policy could not be evaluated, so {:?} is refused",
            call.name()
        )),
    }
}

/// Checks every call a conversation's agent asks permission for against the
/// tool policy of the Drive grant that started its turn, before a person is
/// asked. A refused call is answered as the hook and the turn goes on; the
/// refusal and its reason are saved with the review.
///
/// When the turn's subject holds or held a directory grant, every call but
/// Nessa's own directory tools is decided first by that grant
/// ([`directory_verdict`]): commands and native file and search tools are
/// refused and recorded, whatever the Drive policy says, and the directory
/// tools are left to decide each call themselves.
pub struct DriveToolHook {
    pub drive: Arc<OnceLock<DriveTools>>,
    pub directory: Arc<OnceLock<Arc<DirectoryAccess>>>,
    pub conversation: String,
    pub admitted: Arc<AdmittedPolicies>,
    pub source: ToolSource,
    pub shared: Arc<dyn SharedCalls>,
    pub is_helper: bool,
}

/// Whether a share still lets `person` use `conversation` for the tool call
/// `call` of `tool`, asked again at every call under the share guard (phase
/// 8B), with the decision and its deciding policies committed to the Drive
/// tool audit before it is answered. Called from the hook's own thread, so
/// it may wait.
pub trait SharedCalls: Send + Sync {
    /// `Ok(true)` allowed, `Ok(false)` refused, `Err` not known now or not
    /// recorded.
    fn allowed(&self, conversation: &str, person: &str, call: &str, tool: &str)
        -> Result<bool, ()>;
}

/// What the hook answers for one call of a turn a share started: allowed
/// while a share lets its person use the chat, and otherwise the turn ends,
/// so nothing it still planned runs.
fn shared_verdict(
    shared: &dyn SharedCalls,
    conversation: &str,
    person: &str,
    call: &str,
    tool: &str,
) -> ToolVerdict {
    match shared.allowed(conversation, person, call, tool) {
        Ok(true) => ToolVerdict::Allow,
        Ok(false) => ToolVerdict::refuse(
            "nothing shared with this person lets them use this conversation any more",
            RefusalOutcome::EndTurn,
        ),
        Err(()) => ToolVerdict::refuse(
            "whether this conversation is still shared could not be read or recorded, so the call is refused",
            RefusalOutcome::Continue,
        ),
    }
}

impl InvocationHook for DriveToolHook {
    fn before_permission_review(
        &self,
        call: &ProposedToolCall<'_>,
        _: &InvocationObservationWindow<'_>,
    ) -> Result<ToolVerdict, HookError> {
        if self.is_helper {
            let normalized = helper_tool_call(self.source, call.name());
            return Ok(match helper_refusal(&self.drive, normalized) {
                None => ToolVerdict::Allow,
                Some(reason) => ToolVerdict::refuse(reason, RefusalOutcome::Continue),
            });
        }
        if let Initiator::Shared(person) = call.initiation().initiator() {
            let verdict = shared_verdict(
                self.shared.as_ref(),
                &self.conversation,
                person.person(),
                call.tool_id().as_str(),
                call.name(),
            );
            if !matches!(verdict, ToolVerdict::Allow) {
                return Ok(verdict);
            }
        }
        if let Some(verdict) = self.directory.get().and_then(|directory| {
            directory_verdict(
                directory,
                &self.conversation,
                call.initiation(),
                call.name(),
                call.arguments_json(),
                call.tool_id().as_str(),
            )
        }) {
            return Ok(match verdict {
                Ok(()) => ToolVerdict::Allow,
                Err(reason) => ToolVerdict::refuse(reason, RefusalOutcome::Continue),
            });
        }
        Ok(
            match refusal(
                &self.drive,
                &self.admitted,
                call.initiation(),
                ToolCall::new(self.source, call.name()),
            ) {
                None => ToolVerdict::Allow,
                Some(reason) => ToolVerdict::refuse(reason, RefusalOutcome::Continue),
            },
        )
    }

    /// Record, for a constrained subject, every call the harness ran
    /// without asking: those ran outside Nessa's gate.
    fn after_invocation(
        &self,
        context: &InvocationContext<'_>,
        _: &Result<ExecutionOutcome, AgentError>,
    ) -> Result<(), HookError> {
        let (Some(directory), Some(initiation)) = (self.directory.get(), context.initiation) else {
            return Ok(());
        };
        let Some(subject) = directory_subject(initiation) else {
            return Ok(());
        };
        if !directory.constrained(&subject) {
            return Ok(());
        }
        let call = |id: &str| DirectoryCall {
            conversation: self.conversation.clone(),
            call: id.to_owned(),
            initiator: subject.id().to_owned(),
            surface: "agent".to_owned(),
        };
        for (id, name) in unasked_calls(&context.observations) {
            directory.record_unasked(&subject, &bounded(name), &call(&id));
        }
        if !context.observations.is_complete() {
            directory.record_unasked(&subject, "calls before the observed window", &call(""));
        }
        Ok(())
    }
}

/// The calls `observations` saw run that were never asked about, by id and
/// name, each once. A directory tool decided and recorded its own call.
pub fn unasked_calls(observations: &InvocationObservationWindow<'_>) -> Vec<(String, String)> {
    let mut asked = Vec::new();
    let mut ran: Vec<(String, String)> = Vec::new();
    for event in observations.iter() {
        match event.update() {
            ExecutionUpdate::PermissionRequested { tool_id, .. } => {
                asked.push(tool_id.as_str().to_owned())
            }
            ExecutionUpdate::Tool(tool) | ExecutionUpdate::SubagentTool { update: tool, .. }
                if !ran.iter().any(|(id, _)| id == tool.id().as_str()) =>
            {
                let name = tool.mcp_tool().map_or_else(
                    || tool.title().clone().unwrap_or_default(),
                    |mcp| format!("{}/{}", mcp.server(), mcp.tool()),
                );
                ran.push((tool.id().as_str().to_owned(), name));
            }
            _ => {}
        }
    }
    ran.retain(|(id, name)| !asked.contains(id) && !is_directory_tool(name));
    ran
}

/// The directory subject of a turn: the receiver a grant's turn runs as.
/// The owner's turns have none.
pub fn directory_subject(initiation: &Initiation) -> Option<DirectorySubject> {
    let Initiator::Grant(grant) = initiation.initiator() else {
        return None;
    };
    DirectorySubject::new(DirectorySubjectKind::Receiver, grant.grant().to_owned()).ok()
}

/// Whether a turn `grant` sends on `source` is held to a folder grant its
/// harness cannot keep. A harness that runs commands in its own sandbox
/// without asking cannot keep one, so a constrained subject's turn is
/// refused on it.
pub fn folder_grant_unkept(
    directory: &DirectoryAccess,
    grant: &str,
    source: Option<ToolSource>,
) -> bool {
    !source.is_some_and(ToolSource::keeps_folder_grants)
        && DirectorySubject::new(DirectorySubjectKind::Receiver, grant.to_owned())
            .map_or(true, |subject| directory.constrained(&subject))
}

/// The names of Nessa's directory tools, which open paths through the
/// granted folder's handle and decide each call themselves.
pub const DIRECTORY_TOOLS: [&str; 3] = ["directory_list", "directory_read", "directory_write"];

/// The most of a call's text a decision record keeps.
const MAX_RECORDED_INPUT: usize = 4096;

/// A constrained subject's `call`: `Ok` for one of Nessa's directory
/// tools, which decide and record each call themselves, or why it is
/// refused, decided and recorded by [`DirectoryAccess`]. `None` when the
/// subject is not constrained.
pub fn directory_verdict(
    directory: &DirectoryAccess,
    conversation: &str,
    initiation: &Initiation,
    name: &str,
    arguments_json: &str,
    call: &str,
) -> Option<Result<(), String>> {
    let subject = directory_subject(initiation)?;
    if !directory.constrained(&subject) {
        return None;
    }
    if is_directory_tool(name) {
        return Some(Ok(()));
    }
    let arguments: serde_json::Value = serde_json::from_str(arguments_json).unwrap_or_default();
    let (operation, target) = classify(mcp_tool(name).1, &arguments);
    let decided = directory.decide_and_audit(
        &subject,
        &operation,
        &bounded(format!("{name} {target}")),
        &DirectoryCall {
            conversation: conversation.to_owned(),
            call: call.to_owned(),
            initiator: subject.id().to_owned(),
            surface: "agent".to_owned(),
        },
        None,
    );
    Some(Err(decided.refusal().unwrap_or_else(|| {
        // Cedar admits nothing here today; an allow would still not be
        // bounded to the folder, so it stays refused.
        "this folder grant admits only Nessa's directory tools".to_owned()
    })))
}

/// The MCP server Nessa's directory tools are on.
pub const DIRECTORY_TOOL_SERVER: &str = "nessa-agents";

/// The server and tool a call's name gives (`mcp__server__tool`,
/// `server.tool`, `server/tool`). Only the name the harness gave is read:
/// arguments are the agent's, and never say which tool is called.
fn mcp_tool(name: &str) -> (Option<&str>, &str) {
    if let Some((server, tool)) = name
        .strip_prefix("mcp__")
        .and_then(|rest| rest.split_once("__"))
    {
        return (Some(server), tool);
    }
    match name.split_once(['.', '/']) {
        Some((server, tool)) => (Some(server), tool),
        None => (None, name),
    }
}

/// Whether `name` is one of Nessa's directory tools.
fn is_directory_tool(name: &str) -> bool {
    let (server, tool) = mcp_tool(name);
    server == Some(DIRECTORY_TOOL_SERVER) && DIRECTORY_TOOLS.contains(&tool)
}

/// A command tool's literal argv, or the tool as a tool.
fn classify(tool: &str, arguments: &serde_json::Value) -> (DirectoryOperation, String) {
    const COMMANDS: [&str; 5] = ["Bash", "shell", "exec_command", "local_shell", "run"];
    let text = arguments.to_string();
    if !COMMANDS.contains(&tool) {
        return (DirectoryOperation::Tool, text);
    }
    let argv = match &arguments["command"] {
        serde_json::Value::String(line) => literal_argv(line),
        serde_json::Value::Array(parts) => parts
            .iter()
            .map(|part| part.as_str().map(str::to_owned))
            .collect(),
        _ => arguments["argv"].as_array().and_then(|parts| {
            parts
                .iter()
                .map(|part| part.as_str().map(str::to_owned))
                .collect()
        }),
    };
    let command = argv.and_then(|mut argv: Vec<String>| {
        if argv.is_empty() {
            return None;
        }
        let program = argv.remove(0);
        let program = program.rsplit('/').next().unwrap_or(&program).to_owned();
        DirectoryCommand::new(program, argv).ok()
    });
    match command {
        Some(command) => (
            DirectoryOperation::Exec {
                within: false,
                enforced_boundary: false,
                approval: DirectoryApproval::not_asked(),
                command,
            },
            text,
        ),
        // Not one program with literal arguments: refused as a tool.
        None => (DirectoryOperation::Tool, text),
    }
}

/// `line` split on spaces when it is one program with literal arguments:
/// no shell syntax, quoting, substitution or newline.
fn literal_argv(line: &str) -> Option<Vec<String>> {
    if line
        .chars()
        .any(|c| c.is_control() || ";|&$`<>()'\"\\*?{}[]~#!=".contains(c))
    {
        return None;
    }
    let argv: Vec<String> = line
        .split(' ')
        .filter(|part| !part.is_empty())
        .map(str::to_owned)
        .collect();
    (!argv.is_empty()).then_some(argv)
}

fn bounded(mut text: String) -> String {
    if text.len() > MAX_RECORDED_INPUT {
        let mut end = MAX_RECORDED_INPUT;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text.truncate(end);
    }
    text
}

#[cfg(test)]
#[path = "../../tests/conversation/drive_tools.rs"]
mod tests;
