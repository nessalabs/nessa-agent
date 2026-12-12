//! Ask the agent to show a file its reply names
//! (`docs/state/services/gateway/named-file-nudge.md`, `NamedFileNudge.tla`).
//!
//! An agent sometimes writes a file and says so ("the report is in
//! `report.md`") without calling `publish_file`. When the settled-turn
//! observer gives a chain the chat's owner started, that ended `Completed`
//! with no question waiting, and whose final reply names a regular file
//! inside the chat's folder that is not yet shown, the gateway queues one
//! Nessa input, `nudge-{settled execution}`, asking the agent to publish it.
//! The agent publishes with its own `publish_file`, under its own admission,
//! lease, Cedar check and audit: the gateway publishes nothing itself.
//!
//! "Not yet shown" is two reads of existing owners, never by artifact name:
//! the file's resolved path is not among the resolved paths of the chain's
//! own `publish_file` calls, and its bytes are not the newest version of any
//! artifact the conversation publishes (`published_files`).
//!
//! ```text
//! observer wakes ─▶ look: chain settled? ─▶ check: owner-started, Completed,
//!   no question, folder files named, not the chain's publishes, digests
//!   ─▶ under the submission lock: not held, same lease, no person input,
//!      not already shown ─▶ submit nudge-{settled} ─▶ audit queued / not_queued
//!                       └▶ audit person_spoke / lease_changed / already_shown
//! ```
//!
//! Progress lives in memory only: a nudge a restart catches before it is
//! queued is not made again (stated loss). The queued input survives in the
//! session, and its fixed id makes a second give of the same chain answer
//! from it.
use super::mutation::SubmissionPermit;
use super::settled_turns::{in_record, invocation, Found, SETTLING_LOOKS, SETTLING_LOOK_DELAY};
use super::{
    load_conversation, ConversationCaller, ConversationFolder, ConversationService, SubmissionMode,
    SubmittedMessage, TurnOrigin, Writer,
};
use crate::application::drive_tools::DIRECTORY_TOOL_SERVER;
use crate::application::{
    NamedFileNudgeAudit, NamedFileNudgeAuditRecord, NamedFileNudgeDecision,
    NAMED_FILE_NUDGE_SURFACE, PUBLISH_FILE_TOOL,
};
use crate::timer::clock;
use nessa_protocol::conversation::{domain::ConversationId, nudge};
use nessa_sdk::application::agent_execution::{
    agents::resumed_turn_id,
    executions::ExecutionUpdate,
    sessions::{published_files, CurrentLease, InvocationRecord},
};
use nessa_sdk::domain::agent_execution::executions::ExecutionId;
use nessa_sdk::domain::agent_execution::leases::{LeaseId, LeasePhase};
use nessa_sdk::domain::agent_execution::prompts::MessageSender;
use nessa_sdk::domain::agent_execution::tools::{ToolObservation, ToolStatus};
use nessa_sdk::domain::common::value_objects::Sha256Digest;
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::Arc,
};

/// Paths taken from one reply and tried against the folder, at most.
const MAX_CANDIDATES: usize = 32;
/// Longest path a reply is read as naming.
const MAX_PATH_BYTES: usize = 512;

/// One chain the observer says has settled, as its saved records say.
struct SettledChain {
    /// The chain's invocations, first to last.
    records: Vec<InvocationRecord>,
    outcome: &'static str,
    reply: Option<String>,
    organization: nessa_auth::domain::OrganizationId,
}

impl SettledChain {
    fn start(&self) -> &InvocationRecord {
        &self.records[0]
    }
    fn last(&self) -> &InvocationRecord {
        self.records.last().expect("a chain has an invocation")
    }
}

/// What one look found of the chain an invocation belongs to.
enum Look {
    Settled(Box<SettledChain>),
    /// Its settlement is not saved yet: look again.
    Settling,
    /// A successor follows (its own hook gives it), or the history cannot be
    /// read: nothing more for this wake.
    Over,
}

/// One named file that passed the folder check.
struct Named {
    /// As the reply wrote it.
    name: String,
    resolved: PathBuf,
    /// Its bytes now; `None` when it could not be read.
    digest: Option<Sha256Digest>,
}

impl ConversationService {
    /// Commit the named-file nudge's decisions to `audit`, and so turn the
    /// nudge on. Unbound, no nudge is made.
    pub fn bind_named_file_nudges(&self, audit: Arc<dyn NamedFileNudgeAudit>) {
        let _ = self.inner.named_file_nudges.set(audit);
    }

    pub(super) fn named_file_nudges_bound(&self) -> bool {
        self.inner.named_file_nudges.get().is_some()
    }

    /// The observer's wake for `execution` of `conversation`, run under
    /// `lease`: look until the chain it belongs to has settled, then check
    /// it and queue a nudge when one is owed.
    pub(super) async fn look_for_named_files(
        &self,
        conversation: ConversationId,
        execution: ExecutionId,
        lease: LeaseId,
    ) {
        let Some(audit) = self.inner.named_file_nudges.get().cloned() else {
            return;
        };
        for look in 0..=SETTLING_LOOKS {
            if look > 0 {
                clock::sleep(SETTLING_LOOK_DELAY).await;
            }
            if self.inner.retirement.get().is_some() {
                return;
            }
            match self.settled_chain(&conversation, &execution).await {
                Look::Settled(chain) => {
                    self.check_named_files(&conversation, &chain, &lease, audit.as_ref())
                        .await;
                    return;
                }
                Look::Settling => {}
                Look::Over => return,
            }
        }
    }

    /// The chain `execution` belongs to, once its last invocation's
    /// settlement is saved: read through the observer.
    async fn settled_chain(&self, conversation: &ConversationId, execution: &ExecutionId) -> Look {
        let record = match load_conversation(self.inner.metadata.as_ref(), conversation).await {
            Ok(Some(record)) if record.deletion().is_none() => record,
            _ => return Look::Over,
        };
        let Ok(reader) =
            ConversationCaller::owner_of(&record, NAMED_FILE_NUDGE_SURFACE, execution.as_str())
        else {
            return Look::Over;
        };
        let Some(history) = self.settled_history(conversation, &reader).await else {
            return Look::Over;
        };
        let Some(mut start) = invocation(&history, execution.as_str()) else {
            return Look::Settling;
        };
        // Back to the chain's first invocation, through the SDK's own
        // resumption links.
        for _ in 0..history.len() {
            match start
                .resumed_from
                .as_ref()
                .and_then(|from| invocation(&history, from.as_str()))
            {
                Some(earlier) => start = earlier,
                None => break,
            }
        }
        let (outcome, reply) = match in_record(&history, start, false) {
            Found::Finished(outcome, reply) => (outcome, reply),
            Found::Settling(_) | Found::Waiting(_) => return Look::Settling,
            Found::Continuing => return Look::Over,
        };
        let mut records = vec![start.clone()];
        let mut at = start;
        while let Some(next) = resumed_turn_id(&history, &at.request.execution_id)
            .and_then(|next| invocation(&history, next.as_str()))
        {
            if records.len() > history.len() {
                break;
            }
            records.push(next.clone());
            at = next;
        }
        Look::Settled(Box::new(SettledChain {
            records,
            outcome,
            reply,
            organization: record.organization().clone(),
        }))
    }

    /// The check, then the queue for a chain in scope that named an unshown
    /// file inside the folder.
    async fn check_named_files(
        &self,
        conversation: &ConversationId,
        chain: &SettledChain,
        lease: &LeaseId,
        audit: &dyn NamedFileNudgeAudit,
    ) {
        // Scope (v1): the chat's owner sent the chain's first invocation
        // itself (not a continuation, which is a chain of its own), it ended
        // Completed, and no question waits.
        if chain.outcome != "completed" {
            return;
        }
        match self.turn_origin(conversation, chain.start()).await {
            Ok(TurnOrigin::Person { .. }) => {}
            Ok(_) => return,
            Err(error) => {
                tracing::warn!(conversation_id = %conversation, %error, "a settled chain's origin could not be read for the named-file nudge");
                return;
            }
        }
        match self.inner.summaries.load(conversation).await {
            Ok(summary) if summary.as_ref().and_then(|s| s.ask()).is_none() => {}
            _ => return,
        }
        let Some(reply) = chain.reply.as_deref() else {
            return;
        };
        let Some(files) = self.inner.folder_files.get().cloned() else {
            return;
        };
        let folder = match self.conversation_folder(conversation).await {
            Ok(ConversationFolder::Folder(folder)) => folder,
            _ => return,
        };
        let mut named: Vec<Named> = Vec::new();
        // A name the nudge's text cannot quote is never a candidate.
        for candidate in named_paths(reply)
            .into_iter()
            .filter(|name| nudge::quotable(name))
        {
            let Ok(resolved) = files.resolve(&folder, &candidate).await else {
                continue;
            };
            if named.iter().any(|each| each.resolved == resolved) {
                continue;
            }
            named.push(Named {
                name: candidate,
                resolved,
                digest: None,
            });
        }
        if named.is_empty() {
            return;
        }
        // The chain's own publishes, each call's path resolved again.
        let mut published: HashSet<PathBuf> = HashSet::new();
        for path in publish_paths(&chain.records) {
            if let Ok(resolved) = files.resolve(&folder, &path).await {
                published.insert(resolved);
            }
        }
        let unshown: Vec<Named> = named
            .iter()
            .filter(|each| !published.contains(&each.resolved))
            .map(|each| Named {
                name: each.name.clone(),
                resolved: each.resolved.clone(),
                digest: None,
            })
            .collect();
        let settled = chain.last();
        let mut record = NamedFileNudgeAuditRecord {
            conversation_id: conversation.clone(),
            organization_id: chain.organization.clone(),
            settled_execution: settled.request.execution_id.as_str().to_owned(),
            decision: NamedFileNudgeDecision::AlreadyShown,
            because: None,
            names: named
                .iter()
                .take(nudge::MAX_NUDGE_NAMES)
                .map(|each| each.name.clone())
                .collect(),
            on_behalf_of_principal_id: match nessa_auth::domain::PrincipalId::new(
                settled.actor.principal_id(),
            ) {
                Ok(principal) => principal,
                Err(_) => {
                    tracing::warn!(conversation_id = %conversation, "a settled chain's actor is not a principal: no named-file nudge");
                    return;
                }
            },
            on_behalf_of_surface_id: settled.actor.surface_id().to_owned(),
            observed_at_ms: 0,
        };
        if unshown.is_empty() {
            if let Ok(false) = audit.decided(conversation, &record.settled_execution).await {
                self.commit_decision(audit, record).await;
            }
            return;
        }
        let mut unshown = unshown;
        for each in &mut unshown {
            each.digest = files
                .open(&folder, &each.resolved.to_string_lossy())
                .await
                .ok()
                .map(|file| file.digest);
        }
        self.queue_nudge(conversation, chain, unshown, lease, audit, &mut record)
            .await;
    }

    /// Decide and queue under the conversation's submission lock, which
    /// every submission takes: a person's input either lands before this
    /// decision, and is seen, or after the nudge is queued.
    async fn queue_nudge(
        &self,
        conversation: &ConversationId,
        chain: &SettledChain,
        unshown: Vec<Named>,
        lease: &LeaseId,
        audit: &dyn NamedFileNudgeAudit,
        record: &mut NamedFileNudgeAuditRecord,
    ) {
        let settled = chain.last();
        let nudge_id = nudge::nudge_execution(settled.request.execution_id.as_str());
        if ExecutionId::new(nudge_id.as_str()).is_err() {
            tracing::warn!(conversation_id = %conversation, "a settled execution id leaves no room for its nudge id: no named-file nudge");
            return;
        }
        // The order person sends and thread reports take these in.
        let threads = self.inner.thread_admission.clone().lock_owned().await;
        let admission = self.inner.admission.clone().read_owned().await;
        if self.inner.retirement.get().is_some() {
            return;
        }
        let permit = Arc::new(SubmissionPermit {
            _threads: threads,
            _admission: admission,
            _selection: self.inner.records.mode_changes().lock(conversation).await,
        });
        // The first decision for a chain is its decision: a later look that
        // would decide otherwise (the bytes changed since) does not.
        match audit
            .decided(conversation, settled.request.execution_id.as_str())
            .await
        {
            Ok(false) => {}
            Ok(true) => return,
            Err(error) => {
                tracing::error!(conversation_id = %conversation, %error, "the named-file audit could not be read: no named-file nudge");
                return;
            }
        }
        let snapshot = match self.live(conversation).await {
            Some(live) => live.agent.session_manager().snapshot().await,
            None => None,
        };
        let Some(snapshot) = snapshot else {
            record.decision = NamedFileNudgeDecision::LeaseChanged;
            record.because = Some(format!(
                "settled under lease {}; no live agent now",
                lease.as_str()
            ));
            self.commit_decision(audit, record.clone()).await;
            return;
        };
        // Already held: the input this same chain queued is the answer,
        // whatever changed since.
        if let Some(held) = invocation(&snapshot.invocations, &nudge_id) {
            if held.request.user_message.sender() != &MessageSender::Internal {
                record.decision = NamedFileNudgeDecision::NotQueued;
                record.because = Some("an input that is not the nudge holds its id".to_owned());
                self.commit_decision(audit, record.clone()).await;
            }
            return;
        }
        let live_lease = snapshot
            .lease
            .as_ref()
            .and_then(CurrentLease::held)
            .filter(|held| held.phase() == LeasePhase::Live)
            .map(|held| held.id().clone());
        if live_lease.as_ref() != Some(lease) {
            record.decision = NamedFileNudgeDecision::LeaseChanged;
            record.because = Some(match &live_lease {
                Some(live) => format!(
                    "settled under lease {}; live lease {}",
                    lease.as_str(),
                    live.as_str()
                ),
                None => format!("settled under lease {}; no live lease now", lease.as_str()),
            });
            self.commit_decision(audit, record.clone()).await;
            return;
        }
        let chain_ids: HashSet<&str> = chain
            .records
            .iter()
            .map(|each| each.request.execution_id.as_str())
            .collect();
        match self
            .person_input_after(
                conversation,
                &snapshot.invocations,
                chain.start().request.execution_id.as_str(),
                &chain_ids,
            )
            .await
        {
            Ok(None) => {}
            Ok(Some(input)) => {
                record.decision = NamedFileNudgeDecision::PersonSpoke;
                record.because = Some(format!("person input {input}"));
                self.commit_decision(audit, record.clone()).await;
                return;
            }
            Err(error) => {
                tracing::warn!(conversation_id = %conversation, %error, "the inputs after a settled chain could not be read: no named-file nudge");
                return;
            }
        }
        let shown: HashSet<&Sha256Digest> = published_files(&snapshot.artifacts)
            .into_iter()
            .map(|artifact| artifact.file.digest())
            .collect();
        let names: Vec<String> = unshown
            .iter()
            .filter(|each| !each.digest.as_ref().is_some_and(|d| shown.contains(d)))
            .map(|each| each.name.clone())
            .take(nudge::MAX_NUDGE_NAMES)
            .collect();
        let Some(text) = nudge::nudge_text(&names) else {
            record.decision = NamedFileNudgeDecision::AlreadyShown;
            self.commit_decision(audit, record.clone()).await;
            return;
        };
        record.names = names;
        let actor = &settled.actor;
        let caller = ConversationCaller {
            organization_id: record.organization_id.clone(),
            principal_id: record.on_behalf_of_principal_id.clone(),
            surface_id: actor.surface_id().to_owned(),
            action_id: nudge_id.clone(),
            person: None,
        };
        let answer = self
            .submit_admitted_as_permitted(
                conversation.clone(),
                caller,
                nudge_id,
                SubmittedMessage {
                    text,
                    ..Default::default()
                },
                SubmissionMode::Queue,
                Writer::Nudge(settled.initiation.clone()),
                true,
                Some(permit),
                None,
            )
            .await;
        record.decision = match answer {
            Ok(_) => NamedFileNudgeDecision::Queued,
            Err(failure) => {
                let error = failure.into_error();
                tracing::warn!(conversation_id = %conversation, %error, "a named-file nudge was not queued");
                record.because = Some(format!("the submission answered {error}"));
                NamedFileNudgeDecision::NotQueued
            }
        };
        self.commit_decision(audit, record.clone()).await;
    }

    /// Commit one decision. A failed commit is said in the log.
    async fn commit_decision(
        &self,
        audit: &dyn NamedFileNudgeAudit,
        mut record: NamedFileNudgeAuditRecord,
    ) {
        record.observed_at_ms = self.inner.clock.unix_milliseconds();
        let conversation = record.conversation_id.clone();
        let decision = record.decision.name();
        if let Err(error) = audit.record(record).await {
            tracing::error!(conversation_id = %conversation, decision, %error, "a named-file nudge decision could not be committed");
        }
    }
}

/// The `path` argument of every completed `publish_file` call the chain
/// made, in order.
fn publish_paths(records: &[InvocationRecord]) -> Vec<String> {
    let mut paths = Vec::new();
    for record in records {
        let mut calls: HashMap<String, ToolObservation> = HashMap::new();
        let mut order: Vec<String> = Vec::new();
        for event in &record.events {
            if let ExecutionUpdate::Tool(update) = event.update() {
                let id = update.id().as_str().to_owned();
                let old = calls.remove(&id).unwrap_or_else(|| {
                    order.push(id.clone());
                    ToolObservation::default()
                });
                calls.insert(id, old.with_update(update.clone()));
            }
        }
        for id in order {
            let Some(call) = calls.get(&id) else {
                continue;
            };
            let publish = call.mcp_tool().is_some_and(|tool| {
                tool.server() == DIRECTORY_TOOL_SERVER && tool.tool() == PUBLISH_FILE_TOOL
            });
            if !publish || call.status() != &Some(ToolStatus::Completed) {
                continue;
            }
            let arguments = call
                .mcp_arguments()
                .map(|arguments| arguments.as_str())
                .or_else(|| call.input().map(|input| input.as_str()));
            if let Some(path) = arguments
                .and_then(|json| serde_json::from_str::<serde_json::Value>(json).ok())
                .and_then(|value| value.get("path")?.as_str().map(str::to_owned))
            {
                paths.push(path);
            }
        }
    }
    paths
}

/// The paths a reply names, in order, each once, at most
/// [`MAX_CANDIDATES`]: inline code spans, markdown link targets, and bare
/// words that look like a path (a `/` or a `.` inside). Fenced code blocks
/// are code, not names, and a URL is not a path. A trailing `:line` or
/// `:line:column` is dropped.
pub(super) fn named_paths(reply: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let mut push = |raw: &str| {
        if found.len() >= MAX_CANDIDATES {
            return;
        }
        let path = without_line(raw.trim());
        if path.is_empty()
            || path.len() > MAX_PATH_BYTES
            || path.contains("://")
            || path.starts_with("mailto:")
            || path.contains(['\n', '\r'])
            || found.iter().any(|seen| seen == path)
        {
            return;
        }
        found.push(path.to_owned());
    };
    let mut fenced = false;
    for line in reply.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        let mut rest = line;
        let mut bare = String::new();
        while let Some(open) = rest.find(['`', '[']) {
            bare.push_str(&rest[..open]);
            bare.push(' ');
            let after = &rest[open + 1..];
            if rest[open..].starts_with('`') {
                match after.find('`') {
                    Some(close) => {
                        push(&after[..close]);
                        rest = &after[close + 1..];
                    }
                    None => {
                        rest = after;
                    }
                }
            } else {
                // [text](target): the target; the text is read as words.
                match after.find("](") {
                    Some(mid) if !after[..mid].contains(']') => {
                        bare.push_str(&after[..mid]);
                        bare.push(' ');
                        let target = &after[mid + 2..];
                        match target.find(')') {
                            Some(close) => {
                                push(target[..close].split_whitespace().next().unwrap_or(""));
                                rest = &target[close + 1..];
                            }
                            None => rest = target,
                        }
                    }
                    _ => rest = after,
                }
            }
        }
        bare.push_str(rest);
        for word in bare.split_whitespace() {
            let word = word.trim_matches(|c: char| {
                matches!(
                    c,
                    '(' | ')'
                        | '['
                        | ']'
                        | '{'
                        | '}'
                        | '<'
                        | '>'
                        | '"'
                        | '\''
                        | ','
                        | ';'
                        | '!'
                        | '?'
                        | '*'
                        | '_'
                )
            });
            let word = word.trim_end_matches(['.', ':']);
            let looks_like_a_path = word.contains('/')
                || word.rsplit_once('.').is_some_and(|(stem, extension)| {
                    !stem.is_empty()
                        && !extension.is_empty()
                        && extension.chars().all(|c| c.is_ascii_alphanumeric())
                        && extension.chars().any(|c| c.is_ascii_alphabetic())
                });
            if looks_like_a_path {
                push(word);
            }
        }
    }
    found
}

/// `path` without a trailing `:line` or `:line:column`.
fn without_line(path: &str) -> &str {
    let mut end = path;
    for _ in 0..2 {
        match end.rsplit_once(':') {
            Some((before, digits))
                if !before.is_empty()
                    && !digits.is_empty()
                    && digits.chars().all(|c| c.is_ascii_digit()) =>
            {
                end = before;
            }
            _ => break,
        }
    }
    end
}

#[cfg(test)]
#[path = "../../../tests/conversation/named_file_nudge_paths.rs"]
mod tests;
