use super::mode_audit::commit_once;
use crate::application::{
    AuditedBasis, BrowserAudit, BrowserAuditOutcome, BrowserAuditRecord, ConversationError,
    ConversationFuture,
};
use crate::domain::ChatAccess;
use nessa_auth::application::ports::Clock;
use nessa_local_storage::create_directory;
use serde_json::{json, Value};
use std::{path::PathBuf, sync::Arc};

pub struct DurableBrowserAudit {
    directory: PathBuf,
    clock: Arc<dyn Clock>,
}

impl DurableBrowserAudit {
    pub fn new(directory: PathBuf, clock: Arc<dyn Clock>) -> Result<Self, ConversationError> {
        create_directory(&directory).map_err(|_| ConversationError::Audit)?;
        Ok(Self { directory, clock })
    }
}

fn kept_site(site: &Option<String>) -> Option<&str> {
    site.as_deref().filter(|site| {
        !site.is_empty()
            && site.len() <= 300
            && !site.contains('?')
            && !site.contains('#')
            && !site.contains('\n')
            && !site.contains('\0')
    })
}

fn kept_tab(tab: &Option<String>) -> Option<&str> {
    let tab = tab.as_deref()?;
    let rest = tab.strip_prefix("web:")?;
    if rest.is_empty()
        || rest.len() > 20
        || rest.starts_with('0')
        || !rest.bytes().all(|byte| byte.is_ascii_digit())
    {
        None
    } else {
        Some(tab)
    }
}

fn kept_code(code: &str) -> &str {
    if code.len() <= 32
        && !code.is_empty()
        && code
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte == b'_')
    {
        code
    } else {
        "browser_refused"
    }
}

fn kept_id(text: &str) -> String {
    let kept: String = text
        .chars()
        .filter(|character| {
            character.is_ascii_alphanumeric() || *character == '-' || *character == '_'
        })
        .take(64)
        .collect();
    if kept.is_empty() {
        "turn".to_owned()
    } else {
        kept
    }
}

fn kind_of(tool: &str) -> &'static str {
    match tool {
        "browser_navigate" | "browser_act" => "browser_effect",
        _ => "browser_read",
    }
}

fn basis_json(basis: &AuditedBasis) -> Value {
    match basis {
        AuditedBasis::Card => json!({"kind": "card"}),
        AuditedBasis::AccessLevel { mode } => json!({
            "kind": "access_level",
            "mode": match mode {
                ChatAccess::Ask => "ask",
                ChatAccess::Auto => "auto",
                ChatAccess::Full => "full",
            },
        }),
        AuditedBasis::Rule { rule_id } => json!({"kind": "rule", "ruleId": kept_rule(rule_id)}),
    }
}

fn kept_rule(rule: &str) -> &str {
    if !rule.is_empty()
        && rule.len() <= 128
        && rule
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
    {
        rule
    } else {
        "rule"
    }
}

fn stored(record: &BrowserAuditRecord) -> Value {
    let (phase, outcome) = match &record.outcome {
        BrowserAuditOutcome::Requested => ("requested", Value::Null),
        BrowserAuditOutcome::ReviewAsked { sites } => (
            "review_asked",
            json!({
                "outcome": "review_asked",
                "sites": sites
                    .iter()
                    .filter_map(|site| kept_site(&Some(site.clone())).map(str::to_owned))
                    .collect::<Vec<_>>(),
                "sitesAsked": sites.len(),
            }),
        ),
        BrowserAuditOutcome::Reviewed {
            choice,
            cause,
            answerer,
            rule,
        } => (
            "reviewed",
            json!({
                "outcome": "reviewed",
                "choice": choice.as_str(),
                "cause": cause.map(kept_code),
                "answeredBy": answerer.as_ref().map(|by| json!({
                    "principalId": by.principal,
                    "surfaceId": by.surface,
                    "requestId": by.request,
                    "owner": by.owner,
                })),
                "rule": rule.map(|rule| match rule {
                    Ok(()) => json!({"kept": true}),
                    Err(code) => json!({"kept": false, "cause": kept_code(code)}),
                }),
            }),
        ),
        BrowserAuditOutcome::Granted => ("granted", json!({"outcome": "granted"})),
        BrowserAuditOutcome::NotStarted { code } => (
            "not_started",
            json!({"outcome": "not_started", "code": kept_code(code)}),
        ),
        BrowserAuditOutcome::Replayed { stored } => (
            "replayed",
            json!({"outcome": "replayed", "stored": kept_code(stored)}),
        ),
        BrowserAuditOutcome::Delivered => ("outcome", json!({"outcome": "delivered"})),
        BrowserAuditOutcome::Refused { code } => (
            "outcome",
            json!({"outcome": "refused", "code": kept_code(code)}),
        ),
        BrowserAuditOutcome::Unconfirmed { code } => (
            "outcome",
            json!({"outcome": "unconfirmed", "code": kept_code(code)}),
        ),
    };
    let policies: Vec<&str> = record
        .policies
        .iter()
        .filter(|policy| {
            !policy.is_empty()
                && policy.len() <= 128
                && !policy.contains('?')
                && !policy.contains('#')
                && !policy.contains('\n')
        })
        .take(16)
        .map(String::as_str)
        .collect();
    json!({
        "kind": kind_of(&record.tool),
        "operationId": record.operation_id,
        "phase": phase,
        "conversationId": record.conversation.to_string(),
        "executionId": record.execution,
        "call": record.call,
        "tool": record.tool,
        "tab": kept_tab(&record.tab),
        "site": kept_site(&record.site),
        "policies": policies,
        "basis": record.basis.as_ref().map(basis_json),
        "outcome": outcome,
        "initiator": {
            "organizationId": record.caller.organization_id.as_str(),
            "principalId": record.caller.principal_id.as_str(),
            "surfaceId": record.caller.surface_id,
        },
        "correlationId": record.caller.action_id,
    })
}

impl BrowserAudit for DurableBrowserAudit {
    fn record(&self, record: BrowserAuditRecord) -> ConversationFuture<'_, ()> {
        let phase = match record.outcome {
            BrowserAuditOutcome::Requested => "requested",
            BrowserAuditOutcome::ReviewAsked { .. } => "review-asked",
            BrowserAuditOutcome::Reviewed { .. } => "reviewed",
            BrowserAuditOutcome::Granted => "granted",
            BrowserAuditOutcome::Replayed { .. } => "replayed",
            BrowserAuditOutcome::NotStarted { .. } => "not-started",
            BrowserAuditOutcome::Delivered
            | BrowserAuditOutcome::Refused { .. }
            | BrowserAuditOutcome::Unconfirmed { .. } => "outcome",
        };
        let id = format!(
            "browser-{}-{}-{}-{phase}",
            record.conversation,
            kept_id(&record.execution),
            record.operation_id
        );
        let mut value = stored(&record);
        value["observedAtMs"] = json!(self.clock.unix_milliseconds());
        let directory = self.directory.clone();
        Box::pin(async move {
            nessa_telemetry::blocking(move || keep_attempt(&directory, &id, value))
                .await
                .map_err(|_| ConversationError::Audit)?
        })
    }
}

const ATTEMPTS_KEPT: u32 = 16;

fn keep_attempt(
    directory: &std::path::Path,
    base: &str,
    mut value: Value,
) -> Result<(), ConversationError> {
    for attempt in 1..=ATTEMPTS_KEPT {
        let id = if attempt == 1 {
            base.to_owned()
        } else {
            format!("{base}-{attempt}")
        };
        value["recordId"] = json!(id);
        if commit_once(directory, &id, &value).is_ok() {
            return Ok(());
        }
    }
    Err(ConversationError::Audit)
}

#[cfg(feature = "own-tests")]
#[cfg(test)]
#[path = "../../tests/conversation/browser_audit_sites.rs"]
mod sites_tests;
