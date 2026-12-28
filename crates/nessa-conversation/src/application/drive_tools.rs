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
use std::sync::{Arc, Mutex};

pub struct DriveTools {
    pub grants: Arc<dyn ShareGrants>,
    pub evaluator: Arc<dyn ToolPolicyEvaluator>,
    pub audit: Arc<dyn DriveToolAudit>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DriveAuthority {
    Grant { grant: String, revision: u64 },
    Share,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DriveToolAuditRecord {
    pub conversation_id: ConversationId,
    pub turn: Option<String>,
    pub call: String,
    pub initiator_principal_id: String,
    pub initiator_surface_id: String,
    pub authority: DriveAuthority,
    pub tool: String,
    pub allowed: bool,
    pub rules: Vec<String>,
    pub reason: Option<String>,
}

pub trait DriveToolAudit: Send + Sync {
    fn record(&self, record: DriveToolAuditRecord) -> ConversationFuture<'_, ()>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DriveDecision {
    pub grant: String,
    pub revision: u64,
    pub rules: Vec<String>,
    pub refusal: Option<String>,
}

pub fn checked_source(agent: AgentId) -> Option<ToolSource> {
    ToolSource::of(agent)
}

pub const MAX_ADMITTED_POLICIES: usize = 64;

#[derive(Default)]
pub struct AdmittedPolicies {
    held: Mutex<VecDeque<(String, u64, ToolPolicy)>>,
}

impl AdmittedPolicies {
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

pub fn decision(
    drive: Option<&DriveTools>,
    admitted: &AdmittedPolicies,
    initiation: &Initiation,
    call: ToolCall<'_>,
) -> Option<DriveDecision> {
    let grant = match initiation.initiator() {
        Initiator::Grant(grant) => grant,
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
    let Some(drive) = drive else {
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

pub fn refusal(
    drive: Option<&DriveTools>,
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

pub fn helper_refusal(drive: Option<&DriveTools>, call: ToolCall<'_>) -> Option<String> {
    let Some(drive) = drive else {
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

pub struct DriveToolHook {
    pub drive: Option<Arc<DriveTools>>,
    pub directory: Option<Arc<DirectoryAccess>>,
    pub conversation: String,
    pub admitted: Arc<AdmittedPolicies>,
    pub source: ToolSource,
    pub shared: Arc<dyn SharedCalls>,
    pub is_helper: bool,
}

pub trait SharedCalls: Send + Sync {
    fn allowed(&self, conversation: &str, person: &str, call: &str, tool: &str)
        -> Result<bool, ()>;
}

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
            return Ok(match helper_refusal(self.drive.as_deref(), normalized) {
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
        if let Some(verdict) = self.directory.as_ref().and_then(|directory| {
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
                self.drive.as_deref(),
                &self.admitted,
                call.initiation(),
                ToolCall::new(self.source, call.name()),
            ) {
                None => ToolVerdict::Allow,
                Some(reason) => ToolVerdict::refuse(reason, RefusalOutcome::Continue),
            },
        )
    }

    fn after_invocation(
        &self,
        context: &InvocationContext<'_>,
        _: &Result<ExecutionOutcome, AgentError>,
    ) -> Result<(), HookError> {
        let (Some(directory), Some(initiation)) = (self.directory.as_ref(), context.initiation)
        else {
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

pub fn directory_subject(initiation: &Initiation) -> Option<DirectorySubject> {
    let Initiator::Grant(grant) = initiation.initiator() else {
        return None;
    };
    DirectorySubject::new(DirectorySubjectKind::Receiver, grant.grant().to_owned()).ok()
}

pub fn folder_grant_unkept(
    directory: &DirectoryAccess,
    grant: &str,
    source: Option<ToolSource>,
) -> bool {
    !source.is_some_and(ToolSource::keeps_folder_grants)
        && DirectorySubject::new(DirectorySubjectKind::Receiver, grant.to_owned())
            .map_or(true, |subject| directory.constrained(&subject))
}

pub const DIRECTORY_TOOLS: [&str; 3] = ["directory_list", "directory_read", "directory_write"];

const MAX_RECORDED_INPUT: usize = 4096;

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
        "this folder grant admits only Nessa's directory tools".to_owned()
    })))
}

pub const DIRECTORY_TOOL_SERVER: &str = "nessa-agents";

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

fn is_directory_tool(name: &str) -> bool {
    let (server, tool) = mcp_tool(name);
    server == Some(DIRECTORY_TOOL_SERVER) && DIRECTORY_TOOLS.contains(&tool)
}

pub(super) fn command_argv(tool: &str, arguments: &serde_json::Value) -> Option<Vec<String>> {
    const COMMANDS: [&str; 5] = ["Bash", "shell", "exec_command", "local_shell", "run"];
    if !COMMANDS.contains(&tool) {
        return None;
    }
    match &arguments["command"] {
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
    }
}

fn classify(tool: &str, arguments: &serde_json::Value) -> (DirectoryOperation, String) {
    let text = arguments.to_string();
    let command = command_argv(tool, arguments).and_then(|mut argv: Vec<String>| {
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
        None => (DirectoryOperation::Tool, text),
    }
}

pub(super) fn literal_argv(line: &str) -> Option<Vec<String>> {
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
