use crate::page_limits::{ui_csp, ui_permissions};
use nessa_contract_work::shapes::{
    McpAuthorizationPhase, McpInspectedTool, McpInspectedUi, McpRemoteObservation,
    McpServerAuthorization, McpServerKind, McpServerListEntry, McpServersCheckResult,
    McpServersInspectCut, McpServersListResult,
};
use nessa_conversation::mcp_servers::application::{
    InspectCut, Inspection, ListedServer, ServerList,
};
use nessa_mcp_authorization::application::ListedAuthorization;
use nessa_mcp_authorization::domain::RemoteObservation;
use nessa_protocol::protocol::{OutgoingMessage, ResponseFrame, MAX_PAYLOAD_BYTES};
use serde::Serialize;

const LONGEST_REQUEST_ID: usize = 256;
const DOMAINS_DIGEST: usize = 64;

fn past_the_frame<T: Serialize>(answer: &T) -> usize {
    let id = "\u{1}".repeat(LONGEST_REQUEST_ID);
    ResponseFrame::success(&id, answer)
        .and_then(|frame| OutgoingMessage::Response(frame).to_wire_text())
        .map_or(usize::MAX, |text| {
            text.len().saturating_sub(MAX_PAYLOAD_BYTES as usize)
        })
}

pub(super) fn fits<T: Serialize>(answer: &T) -> bool {
    past_the_frame(answer) == 0
}

pub fn list_fits(list: &ServerList) -> bool {
    let mut list = listed(list.clone());
    for server in list
        .items
        .iter_mut()
        .filter(|server| server.mcp_server_id.is_some())
    {
        server.authorization = Some(longest_sign_in());
    }
    fits(&list)
}

fn longest_sign_in() -> McpServerAuthorization {
    McpServerAuthorization {
        phase: McpAuthorizationPhase::AuthorizationIncomplete,
        generation: u64::MAX,
        token_expired: false,
        refresh_failing: false,
        scope_required: false,
        remote_observation: Some(McpRemoteObservation::Acknowledged),
        domains_digest: Some("d".repeat(DOMAINS_DIGEST)),
    }
}

fn row(listed: ListedServer) -> McpServerListEntry {
    let ListedServer {
        server,
        env_names,
        enabled,
        managed,
        remote_id,
        url,
    } = listed;
    let launched = url.is_none();
    McpServerListEntry {
        kind: if launched {
            McpServerKind::Stdio
        } else {
            McpServerKind::Remote
        },
        name: server.name().to_owned(),
        command: launched.then(|| server.command().to_string_lossy().into_owned()),
        args: launched.then(|| server.args().to_vec()),
        env_names: launched.then_some(env_names),
        enabled,
        managed,
        mcp_server_id: remote_id,
        url,
        authorization: None,
    }
}

pub(super) fn listed(list: ServerList) -> McpServersListResult {
    McpServersListResult {
        complete: true,
        revision: list.revision,
        items: list.servers.into_iter().map(row).collect(),
    }
}

pub(super) fn sign_in(facts: ListedAuthorization) -> McpServerAuthorization {
    McpServerAuthorization {
        phase: match facts.phase {
            "unauthenticated" => McpAuthorizationPhase::Unauthenticated,
            "pending_consent" => McpAuthorizationPhase::PendingConsent,
            "ready" => McpAuthorizationPhase::Ready,
            "scope_required" => McpAuthorizationPhase::ScopeRequired,
            "authorization_incomplete" => McpAuthorizationPhase::AuthorizationIncomplete,
            "revoking" => McpAuthorizationPhase::Revoking,
            "revocation_incomplete" => McpAuthorizationPhase::RevocationIncomplete,
            _ => McpAuthorizationPhase::ConsentNeeded,
        },
        generation: facts.generation,
        token_expired: facts.token_expired,
        refresh_failing: facts.refresh_failing,
        scope_required: facts.scope_required,
        remote_observation: facts.remote.map(observed),
        domains_digest: facts.domains_digest,
    }
}

pub(super) fn observed(remote: RemoteObservation) -> McpRemoteObservation {
    match remote {
        RemoteObservation::Acknowledged => McpRemoteObservation::Acknowledged,
        RemoteObservation::Unsupported => McpRemoteObservation::Unsupported,
        RemoteObservation::Unconfirmed => McpRemoteObservation::Unconfirmed,
    }
}

pub(super) fn inspected(inspection: Inspection) -> McpServersCheckResult {
    let mut result = McpServersCheckResult {
        complete: inspection.cut.is_none(),
        cut: inspection.cut.map(|cut| match cut {
            InspectCut::Tools => McpServersInspectCut::Tools,
            InspectCut::Ui => McpServersInspectCut::Ui,
            InspectCut::Bytes => McpServersInspectCut::Bytes,
            InspectCut::Stopping => McpServersInspectCut::Stopping,
        }),
        tools: inspection
            .tools
            .into_iter()
            .map(|tool| McpInspectedTool {
                name: tool.name,
                read_only_hint: tool.read_only_hint,
                destructive_hint: tool.destructive_hint,
                ui: tool.ui.map(|ui| McpInspectedUi {
                    uri: ui.uri,
                    csp: ui_csp(&ui.csp),
                    permissions: ui_permissions(ui.permissions),
                }),
            })
            .collect(),
    };
    loop {
        let over = past_the_frame(&result);
        if over == 0 || result.tools.is_empty() {
            return result;
        }
        let mut dropped = 0;
        while dropped < over {
            let Some(tool) = result.tools.pop() else {
                break;
            };
            dropped += serde_json::to_vec(&tool).map_or(1, |bytes| bytes.len() + 1);
        }
        result.complete = false;
        result.cut.get_or_insert(McpServersInspectCut::Bytes);
    }
}
