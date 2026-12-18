use super::mode_audit::write_once;
use crate::application::{
    BrowserReadAudit, BrowserReadAuditOutcome, BrowserReadAuditRecord, ConversationError,
    ConversationFuture,
};
use nessa_auth::application::ports::Clock;
use nessa_local_storage::create_directory;
use serde_json::{json, Value};
use std::{path::PathBuf, sync::Arc};

pub struct DurableBrowserReadAudit {
    directory: PathBuf,
    clock: Arc<dyn Clock>,
}

impl DurableBrowserReadAudit {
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

fn stored(record: &BrowserReadAuditRecord) -> Value {
    let (phase, outcome) = match &record.outcome {
        BrowserReadAuditOutcome::Requested => ("requested", Value::Null),
        BrowserReadAuditOutcome::ReviewAsked { sites } => (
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
        BrowserReadAuditOutcome::Reviewed {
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
        BrowserReadAuditOutcome::Delivered => ("outcome", json!({"outcome": "delivered"})),
        BrowserReadAuditOutcome::Refused { code } => (
            "outcome",
            json!({"outcome": "refused", "code": kept_code(code)}),
        ),
        BrowserReadAuditOutcome::Unconfirmed { code } => (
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
        "kind": "browser_read",
        "operationId": record.operation_id,
        "phase": phase,
        "conversationId": record.conversation.to_string(),
        "executionId": record.execution,
        "call": record.call,
        "tool": record.tool,
        "tab": kept_tab(&record.tab),
        "site": kept_site(&record.site),
        "policies": policies,
        "outcome": outcome,
        "initiator": {
            "organizationId": record.caller.organization_id.as_str(),
            "principalId": record.caller.principal_id.as_str(),
            "surfaceId": record.caller.surface_id,
        },
        "correlationId": record.caller.action_id,
    })
}

impl BrowserReadAudit for DurableBrowserReadAudit {
    fn record(&self, record: BrowserReadAuditRecord) -> ConversationFuture<'_, ()> {
        let phase = match record.outcome {
            BrowserReadAuditOutcome::Requested => "requested",
            BrowserReadAuditOutcome::ReviewAsked { .. } => "review-asked",
            BrowserReadAuditOutcome::Reviewed { .. } => "reviewed",
            BrowserReadAuditOutcome::Delivered
            | BrowserReadAuditOutcome::Refused { .. }
            | BrowserReadAuditOutcome::Unconfirmed { .. } => "outcome",
        };
        let id = format!("browser-read-{}-{phase}", record.operation_id);
        let mut value = stored(&record);
        value["recordId"] = json!(id);
        value["observedAtMs"] = json!(self.clock.unix_milliseconds());
        Box::pin(write_once(self.directory.clone(), id, value))
    }
}

#[cfg(test)]
#[path = "../../tests/conversation/browser_read_audit_sites.rs"]
mod sites_tests;
