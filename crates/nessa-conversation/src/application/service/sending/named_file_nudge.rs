use super::super::{
    load_conversation, ConversationCaller, ConversationFolder, ConversationService, SubmissionMode,
    SubmittedMessage, TurnOrigin, Writer,
};
use super::mutation::SubmissionPermit;
use super::settled_turns::{
    in_record, invocation, Found, SettledHistory, SETTLING_LOOKS, SETTLING_LOOK_DELAY,
};
use crate::application::drive_tools::DIRECTORY_TOOL_SERVER;
use crate::application::{
    artifact_kind, media_type_for, FolderFiles, NamedFileFound, NamedFileNudgeAudit,
    NamedFileNudgeAuditRecord, NamedFileNudgeDecision, NAMED_FILE_NUDGE_SURFACE, PUBLISH_FILE_TOOL,
};
use crate::timer::clock;
use nessa_agent_domain::agent_execution::executions::ExecutionId;
use nessa_agent_domain::agent_execution::leases::{LeaseId, LeasePhase};
use nessa_agent_domain::agent_execution::prompts::MessageSender;
use nessa_agent_domain::agent_execution::tools::{
    ToolCallUpdate, ToolContentView, ToolKind, ToolObservation, ToolStatus,
};
use nessa_agent_domain::common::value_objects::Sha256Digest;
use nessa_agent_ports::agent_execution::{
    agents::resumed_turn_id,
    executions::ExecutionUpdate,
    sessions::{CurrentLease, InvocationRecord},
};
use nessa_conversation_core::ConversationId;
use nessa_session_view::nudge;
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::Arc,
};

const MAX_CANDIDATES: usize = 32;
const MAX_PATH_BYTES: usize = 512;
const MAX_EARLIER_PATHS: usize = 1024;

struct SettledChain {
    records: Vec<InvocationRecord>,
    history: SettledHistory,
    earlier: usize,
    outcome: &'static str,
    reply: Option<String>,
    organization: nessa_auth_ports::domain::OrganizationId,
}

impl SettledChain {
    fn start(&self) -> &InvocationRecord {
        &self.records[0]
    }
    fn last(&self) -> &InvocationRecord {
        self.records.last().expect("a chain has an invocation")
    }
}

enum Look {
    Settled(Box<SettledChain>),
    Settling,
    Over,
}

struct Named {
    name: String,
    resolved: PathBuf,
    digest: Option<Sha256Digest>,
    found: NamedFileFound,
}

impl ConversationService {
    pub fn bind_named_file_nudges(&self, audit: Arc<dyn NamedFileNudgeAudit>) {
        assert!(
            self.inner.sending.named_file_nudges.set(audit).is_ok(),
            "named_file_nudges wired once"
        );
    }

    pub(in crate::application::service) fn named_file_nudges_bound(&self) -> bool {
        self.inner.sending.named_file_nudges.get().is_some()
    }

    pub(in crate::application::service) async fn look_for_named_files(
        &self,
        conversation: ConversationId,
        execution: ExecutionId,
        lease: LeaseId,
    ) {
        let Some(audit) = self.inner.sending.named_file_nudges.get().cloned() else {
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
        if history.posts_only() {
            return Look::Over;
        }
        let Some(mut start) = invocation(&history, execution.as_str()) else {
            return Look::Settling;
        };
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
        let earlier = history
            .iter()
            .position(|record| record.request.execution_id == start.request.execution_id)
            .unwrap_or(0);
        Look::Settled(Box::new(SettledChain {
            records,
            earlier,
            history,
            outcome,
            reply,
            organization: record.organization().clone(),
        }))
    }

    async fn check_named_files(
        &self,
        conversation: &ConversationId,
        chain: &SettledChain,
        lease: &LeaseId,
        audit: &dyn NamedFileNudgeAudit,
    ) {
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
        let Some(files) = self.folder_files() else {
            return;
        };
        let folder = match self.conversation_folder(conversation).await {
            Ok(ConversationFolder::Folder(folder)) => folder,
            _ => return,
        };
        let calls: Vec<Call> = chain.records.iter().flat_map(calls_in).collect();
        let first_seen = if created_documents(Vec::new(), calls.iter().cloned())
            .created
            .is_empty()
        {
            FirstSeen::default()
        } else {
            let earlier: Vec<Call> = chain.history[..chain.earlier]
                .iter()
                .flat_map(calls_in)
                .collect();
            created_documents(
                earlier
                    .iter()
                    .flat_map(|call| call.touched.iter().map(String::as_str))
                    .collect(),
                calls,
            )
        };
        let named =
            named_candidates(files.as_ref(), &folder, &first_seen, chain.reply.as_deref()).await;
        if named.is_empty() {
            return;
        }
        let mut published: HashSet<PathBuf> = HashSet::new();
        for path in publish_paths(&chain.records) {
            if let Ok(found) = files.resolve(&folder, &path).await {
                published.insert(found.real);
            }
        }
        let unshown: Vec<Named> = named
            .iter()
            .filter(|each| !published.contains(&each.resolved))
            .map(|each| Named {
                name: each.name.clone(),
                resolved: each.resolved.clone(),
                digest: None,
                found: each.found,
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
            found: named
                .iter()
                .take(nudge::MAX_NUDGE_NAMES)
                .map(|each| each.found)
                .collect(),
            on_behalf_of_principal_id: match nessa_auth_ports::domain::PrincipalId::new(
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
            match audit.decided(conversation, &record.settled_execution).await {
                Ok(false) => self.commit_decision(audit, record).await,
                Ok(true) => {}
                Err(error) => {
                    tracing::error!(conversation_id = %conversation, %error, "the named-file audit could not be read: no named-file nudge");
                }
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
        let threads = self.thread_admission(conversation).await;
        let admission = self.inner.admission.clone().read_owned().await;
        if self.inner.retirement.get().is_some() {
            return;
        }
        let permit = Arc::new(SubmissionPermit {
            profile: Default::default(),
            _outer: Some((threads, admission)),
            _selection: self.inner.records.mode_changes().lock(conversation).await,
        });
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
            Some(live) => live.agent.session().snapshot().await,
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
        let linked = match self.linked_artifacts(conversation).await {
            Ok(linked) => linked,
            Err(error) => {
                tracing::warn!(conversation_id = %conversation, %error, "a chat's files could not be read: no named-file nudge");
                return;
            }
        };
        let shown: HashSet<&Sha256Digest> = linked.iter().map(|linked| &linked.digest).collect();
        let asked: Vec<&Named> = unshown
            .iter()
            .filter(|each| !each.digest.as_ref().is_some_and(|d| shown.contains(d)))
            .take(nudge::MAX_NUDGE_NAMES)
            .collect();
        let names: Vec<String> = asked.iter().map(|each| each.name.clone()).collect();
        let Some(text) = nudge::nudge_text(&names) else {
            record.decision = NamedFileNudgeDecision::AlreadyShown;
            self.commit_decision(audit, record.clone()).await;
            return;
        };
        record.names = names;
        record.found = asked.iter().map(|each| each.found).collect();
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

fn shows_as_artifact(path: &str) -> bool {
    artifact_kind(media_type_for(path).as_str()).shows_in_chat()
}

#[derive(Clone, Debug)]
pub(in crate::application::service) struct Call {
    pub(in crate::application::service) seen: ToolObservation,
    pub(in crate::application::service) touched: Vec<String>,
}

impl Call {
    pub(in crate::application::service) fn of(
        updates: impl IntoIterator<Item = ToolCallUpdate>,
    ) -> Self {
        let mut call = Call {
            seen: ToolObservation::default(),
            touched: Vec::new(),
        };
        for update in updates {
            call.add(update);
        }
        call
    }

    fn add(&mut self, update: ToolCallUpdate) {
        self.touch(&update);
        self.seen = std::mem::take(&mut self.seen).with_update(update);
    }

    fn touch(&mut self, update: &ToolCallUpdate) {
        let paths =
            update
                .locations()
                .iter()
                .flatten()
                .map(|location| location.path().as_str())
                .chain(update.content().iter().flatten().filter_map(
                    |content| match content.view() {
                        ToolContentView::Diff { path, .. } => Some(path.as_str()),
                        _ => None,
                    },
                ));
        for path in paths {
            if !self.touched.iter().any(|each| each == path) {
                self.touched.push(path.to_owned());
            }
        }
    }
}

pub(in crate::application::service) fn calls_in(record: &InvocationRecord) -> Vec<Call> {
    let mut calls: HashMap<String, Call> = HashMap::new();
    let mut order: Vec<String> = Vec::new();
    for event in &record.events {
        if let ExecutionUpdate::Tool(update) | ExecutionUpdate::SubagentTool { update, .. } =
            event.update()
        {
            let id = update.id().as_str().to_owned();
            let call = calls.entry(id.clone()).or_insert_with(|| {
                order.push(id);
                Call::of([])
            });
            call.add(update.clone());
        }
    }
    order
        .into_iter()
        .filter_map(|id| calls.remove(&id))
        .collect()
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(in crate::application::service) struct FirstSeen {
    pub(in crate::application::service) created: Vec<(usize, String)>,
    pub(in crate::application::service) seen: Vec<(usize, String)>,
}

async fn named_candidates(
    files: &dyn FolderFiles,
    folder: &Path,
    first_seen: &FirstSeen,
    reply: Option<&str>,
) -> Vec<Named> {
    let mut named: Vec<Named> = Vec::new();
    let mut seen: Vec<(usize, PathBuf)> = Vec::new();
    for (at, path) in &first_seen.seen {
        if let Ok(found) = files.resolve(folder, path).await {
            seen.push((*at, found.real));
        }
    }
    for (at, candidate) in &first_seen.created {
        let Ok(found) = files.resolve(folder, candidate).await else {
            continue;
        };
        if seen
            .iter()
            .any(|(seen_at, real)| seen_at < at && *real == found.real)
            || !shows_as_artifact(&found.inside)
            || !nudge::quotable(&found.inside)
            || named.iter().any(|each| each.resolved == found.real)
        {
            continue;
        }
        named.push(Named {
            name: found.inside,
            resolved: found.real,
            digest: None,
            found: NamedFileFound::Created,
        });
    }
    for candidate in reply
        .map(named_paths)
        .unwrap_or_default()
        .into_iter()
        .filter(|name| nudge::quotable(name))
    {
        if named.len() >= MAX_CANDIDATES {
            break;
        }
        let Ok(found) = files.resolve(folder, &candidate).await else {
            continue;
        };
        if named.iter().any(|each| each.resolved == found.real) {
            continue;
        }
        named.push(Named {
            name: candidate,
            resolved: found.real,
            digest: None,
            found: NamedFileFound::Named,
        });
    }
    named
}

pub(in crate::application::service) fn created_documents(
    before: Vec<&str>,
    chain: impl IntoIterator<Item = Call>,
) -> FirstSeen {
    let mut first = FirstSeen::default();
    let mut order = 0;
    let mut mentioned: HashSet<String> = HashSet::new();
    let mut seen: Vec<(usize, String)> = Vec::new();
    for path in before {
        if mentioned.insert(path.to_owned()) {
            seen.push((order, path.to_owned()));
        }
    }
    order += 1;
    for call in chain {
        let creates = call.seen.kind() == &Some(ToolKind::Edit)
            && call.seen.status() == &Some(ToolStatus::Completed);
        for content in call.seen.content().iter().flatten() {
            let ToolContentView::Diff {
                path, old: None, ..
            } = content.view()
            else {
                continue;
            };
            let path = path.as_str();
            if creates
                && !mentioned.contains(path)
                && path.len() <= MAX_PATH_BYTES
                && shows_as_artifact(path)
                && first.created.len() < MAX_CANDIDATES
            {
                first.created.push((order, path.to_owned()));
            }
        }
        for path in &call.touched {
            if mentioned.insert(path.clone()) {
                seen.push((order, path.clone()));
            }
        }
        order += 1;
    }
    let Some(last) = first.created.iter().map(|(at, _)| *at).max() else {
        return first;
    };
    first.seen = seen
        .into_iter()
        .filter(|(at, path)| *at < last && !first.created.iter().any(|(_, each)| each == path))
        .collect();
    if first.seen.len() > MAX_EARLIER_PATHS {
        return FirstSeen::default();
    }
    first
}

fn publish_paths(records: &[InvocationRecord]) -> Vec<String> {
    let mut paths = Vec::new();
    for call in records.iter().flat_map(calls_in).map(|call| call.seen) {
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
    paths
}

pub(in crate::application::service) fn named_paths(reply: &str) -> Vec<String> {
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
#[path = "../../../../tests/conversation/named_file_nudge_paths.rs"]
mod tests;
