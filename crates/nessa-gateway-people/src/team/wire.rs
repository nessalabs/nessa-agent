use nessa_auth::domain::GroupId;
use nessa_contract_people::shapes::{
    AgentProfile, ConnectorKind as WireKind, ConnectorStatus, ConnectorsAuthorizeResult,
    TeamConnector, TeamProfileModel,
};
use nessa_conversation::application::{ListedConnector, ListedProfile, TeamModel};
use nessa_gateway_frame::Refused;
use nessa_mcp_authorization::application::team_connectors::ConnectorKind;
use nessa_mcp_authorization::application::team_owner::{TeamAuthorize, TeamConnectorStatus};
use nessa_product_values::shapes::ApprovalMode;
use nessa_session_view::domain::ConversationApprovalMode;

use super::well_formed;

pub(super) fn owner_filter<E>(id: Option<String>) -> Result<Option<GroupId>, Refused<E>> {
    id.map(|id| well_formed(GroupId::new(id).ok())).transpose()
}

pub(super) fn stored_mode(mode: ApprovalMode) -> ConversationApprovalMode {
    match mode {
        ApprovalMode::Ask => ConversationApprovalMode::Ask,
        ApprovalMode::Auto => ConversationApprovalMode::Auto,
        ApprovalMode::Full => ConversationApprovalMode::Full,
    }
}

fn told_mode(mode: ConversationApprovalMode) -> ApprovalMode {
    match mode {
        ConversationApprovalMode::Ask => ApprovalMode::Ask,
        ConversationApprovalMode::Auto => ApprovalMode::Auto,
        ConversationApprovalMode::Full => ApprovalMode::Full,
    }
}

pub(super) fn profile(listed: ListedProfile) -> AgentProfile {
    let ListedProfile { profile, bound } = listed;
    let connectors = profile.connectors.iter();
    AgentProfile {
        profile_id: profile.id.as_str().to_owned(),
        owner_id: profile.owner.as_str().to_owned(),
        name: profile.name.as_str().to_owned(),
        agent: profile.agent.name().to_owned(),
        model: profile.model.as_str().to_owned(),
        approval_mode: told_mode(profile.approval_mode),
        connector_ids: connectors.map(|id| id.as_str().to_owned()).collect(),
        bound_sessions: bound,
    }
}

pub(super) fn team_model(model: TeamModel) -> TeamProfileModel {
    TeamProfileModel {
        agent: model.agent.name().to_owned(),
        model_id: model.model.as_str().to_owned(),
        display_name: model.display_name,
    }
}

pub(super) fn connector(listed: ListedConnector, status: TeamConnectorStatus) -> TeamConnector {
    let ListedConnector {
        connector,
        attached_to,
    } = listed;
    let (kind, url, installation_id) = match &connector.kind {
        ConnectorKind::RemoteMcp { url } => {
            (WireKind::RemoteMcp, Some(url.as_str().to_owned()), None)
        }
        ConnectorKind::GithubApp { installation, .. } => {
            (WireKind::GithubApp, None, Some(*installation))
        }
    };
    let (status, generation) = match status {
        TeamConnectorStatus::Ready { generation } => (ConnectorStatus::Ready, Some(generation)),
        TeamConnectorStatus::NeedsConsent => (ConnectorStatus::NeedsConsent, None),
        TeamConnectorStatus::ConsentPending => (ConnectorStatus::ConsentPending, None),
        TeamConnectorStatus::NotRequired => (ConnectorStatus::NotRequired, None),
        TeamConnectorStatus::Unavailable => (ConnectorStatus::Unavailable, None),
    };
    let attached_to = attached_to.iter();
    TeamConnector {
        connector_id: connector.id.as_str().to_owned(),
        owner_id: connector.owner.as_str().to_owned(),
        kind,
        name: connector.name.as_str().to_owned(),
        url,
        installation_id,
        status,
        generation,
        attached_to: attached_to.map(|id| id.as_str().to_owned()).collect(),
    }
}

pub(super) fn authorized(answer: TeamAuthorize) -> ConnectorsAuthorizeResult {
    let settled = |status: &str, generation| ConnectorsAuthorizeResult {
        status: status.to_owned(),
        attempt_id: None,
        consent_url: None,
        deadline_ms: None,
        generation,
    };
    match answer {
        TeamAuthorize::Ready { generation } => settled("ready", Some(generation)),
        TeamAuthorize::NotRequired => settled("not_required", None),
        TeamAuthorize::PendingConsent {
            attempt_id,
            start_url,
            deadline_ms,
        } => ConnectorsAuthorizeResult {
            status: "pending_consent".to_owned(),
            attempt_id: Some(attempt_id),
            consent_url: Some(start_url),
            deadline_ms: Some(deadline_ms),
            generation: None,
        },
    }
}
