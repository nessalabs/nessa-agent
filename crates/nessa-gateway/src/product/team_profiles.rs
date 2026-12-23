use super::socket::{failure, failure_with_details, success};
use super::state::ProductRouteState;
use crate::conversation::application::agent_profiles::{
    profile_id_from_entropy, team_agent, AgentProfile, ProfileChange, ProfileName,
};
use crate::conversation::application::{
    ConversationCaller, ListedConnector, ListedProfile, ProfileTarget, RegistryCaller,
    TeamRegistryError,
};
use crate::conversation::domain::{ChannelId, ProfileId};
use crate::product::method_list::ProductMethod;
use nessa_auth::application::ports::AccessHold;
use nessa_auth::application::session::{AuthenticatedSession, ReadCurrentSession};
use nessa_auth::domain::GroupId;
use nessa_contract_people::shapes::{
    AgentProfile as WireProfile, ConnectorAuthorizeResult, ConnectorChangeResult,
    ConnectorCreateParams, ConnectorKind as WireKind, ConnectorListParams, ConnectorListResult,
    ConnectorRefParams, ConnectorStatus, GithubAppReadResult, GithubAppRegisterParams,
    GithubAppRegisterResult, ProfileChangeResult, ProfileConnectorParams, ProfileListParams,
    ProfileListResult, ProfileRemoveParams, ProfileSaveParams, TeamConnector as WireConnector,
};
use nessa_deployment::application::Revision;
use nessa_mcp_authorization::application::team_connectors::{
    ConnectorChange, ConnectorId, ConnectorKind, ConnectorName, TeamConnector, GITHUB_APP_KIND,
};
use nessa_mcp_authorization::application::team_owner::{
    TeamAuthorize, TeamConnectorStatus, TeamRevoke,
};
use nessa_product_values::shapes::ApprovalMode;
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use nessa_session_view::domain::ConversationId;
use nessa_session_view::domain::{ConversationApprovalMode, ConversationModelId};
use nessa_types::agents::AgentId;
use serde::de::DeserializeOwned;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::sync::Arc;
use std::time::Duration;

const REVOKE_ATTEMPTS: u32 = 4;
const REVOKE_BACKOFF: Duration = Duration::from_millis(250);

pub struct RegistryPresence(pub Arc<Service>);

#[async_trait::async_trait]
impl nessa_mcp_authorization::application::team_credentials::ConnectorPresence
    for RegistryPresence
{
    async fn present(
        &self,
        organization: &nessa_auth::domain::OrganizationId,
        connector: &ConnectorId,
    ) -> Result<bool, nessa_mcp_authorization::application::RecordFailure> {
        self.0
            .connector_present(organization, connector)
            .await
            .map_err(|_| nessa_mcp_authorization::application::RecordFailure::Unavailable)
    }
}

fn initiator(who: RegistryCaller<'_>) -> String {
    format!("principal:{}", who.caller.principal_id.as_str())
}

#[derive(Clone, Copy)]
enum Registry {
    Profiles,
    Connectors,
}

impl Registry {
    fn code(self, error: &TeamRegistryError) -> &'static str {
        match (self, error) {
            (_, TeamRegistryError::Refused(code)) => code,
            (_, TeamRegistryError::Reused) => "invalid_request",
            (_, TeamRegistryError::Stale(_)) => "revision_conflict",
            (Self::Profiles, TeamRegistryError::Forbidden) => "profile_forbidden",
            (Self::Connectors, TeamRegistryError::Forbidden) => "connector_forbidden",
            (Self::Profiles, TeamRegistryError::OwnerNotFound) => "profile_owner_not_found",
            (Self::Connectors, TeamRegistryError::OwnerNotFound) => "connector_owner_not_found",
            (_, TeamRegistryError::NotAttachable) => "connector_not_attachable",
            (Self::Profiles, TeamRegistryError::Unavailable) => "profile_store_unavailable",
            (Self::Connectors, TeamRegistryError::Unavailable) => "connector_store_unavailable",
        }
    }

    fn unavailable(self) -> &'static str {
        self.code(&TeamRegistryError::Unavailable)
    }
}

pub(super) async fn dispatch(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    method: ProductMethod,
    frame: RequestFrame,
) -> OutgoingMessage {
    let registry = match method {
        ProductMethod::ConnectorList
        | ProductMethod::ConnectorCreate
        | ProductMethod::ConnectorRemove
        | ProductMethod::ConnectorAuthorize
        | ProductMethod::ConnectorRevoke
        | ProductMethod::GithubAppRead
        | ProductMethod::GithubAppRegister => Registry::Connectors,
        _ => Registry::Profiles,
    };
    let Some(service) = state.conversation.service.as_ref() else {
        return failure(&frame.id, registry.unavailable());
    };
    let changes = !matches!(
        method,
        ProductMethod::ProfileList | ProductMethod::ConnectorList | ProductMethod::GithubAppRead
    );
    let verified = match method {
        ProductMethod::ConnectorCreate => github_preflight(state, service, session, &frame).await,
        _ => Ok(None),
    };
    let held = if changes {
        match hold(state, session).await {
            Ok(held) => held,
            Err(_) => return failure(&frame.id, registry.unavailable()),
        }
    } else {
        None
    };
    let Ok(snapshot) = (ReadCurrentSession {
        access: state.access.as_ref(),
        clock: state.clock.as_ref(),
    })
    .execute(session)
    .await
    else {
        return failure(&frame.id, registry.unavailable());
    };
    let caller = super::conversation::caller(session, frame.id.clone());
    let role = held.as_ref().map_or_else(
        || snapshot.membership.role(),
        |held| held.snapshot.membership.role(),
    );
    let who = RegistryCaller {
        caller: &caller,
        role,
    };
    let id = frame.id.clone();
    let answer = match method {
        ProductMethod::ProfileList => list_profiles(service, who, frame.params).await,
        ProductMethod::ConnectorList => list_connectors(state, service, who, frame.params).await,
        ProductMethod::ConnectorCreate | ProductMethod::ConnectorRemove => {
            change_connector(state, service, who, method, frame.params, held, verified).await
        }
        ProductMethod::ConnectorAuthorize | ProductMethod::ConnectorRevoke => {
            connector_credential(state, service, who, method, frame.params, held).await
        }
        ProductMethod::GithubAppRead | ProductMethod::GithubAppRegister => {
            let answer = github_app(state, service, who, method, frame.params).await;
            drop(held);
            answer
        }
        _ => {
            let answer = change_profile(state, service, who, method, frame.params).await;
            drop(held);
            answer
        }
    };
    match answer {
        Ok(answer) => answer.into_message(&id),
        Err(Refusal::Invalid) => failure(&id, "invalid_request"),
        Err(Refusal::Registry(TeamRegistryError::Stale(revision))) => failure_with_details(
            &id,
            "revision_conflict",
            json!({ "revision": revision.get() }),
        ),
        Err(Refusal::Registry(error)) => {
            let code = registry.code(&error);
            tracing::info!(code, "team registry command refused");
            failure(&id, code)
        }
        Err(Refusal::Code(code)) => failure(&id, code),
    }
}

enum Answer {
    Profiles(ProfileListResult),
    Connectors(ConnectorListResult),
    Profile(ProfileChangeResult),
    Connector(ConnectorChangeResult),
    Authorized(ConnectorAuthorizeResult),
    GithubApp(GithubAppReadResult),
    GithubAppRegister(GithubAppRegisterResult),
}

impl Answer {
    fn into_message(self, id: &str) -> OutgoingMessage {
        match self {
            Self::Profiles(result) => success(id, &result),
            Self::Connectors(result) => success(id, &result),
            Self::Profile(result) => success(id, &result),
            Self::Connector(result) => success(id, &result),
            Self::Authorized(result) => success(id, &result),
            Self::GithubApp(result) => success(id, &result),
            Self::GithubAppRegister(result) => success(id, &result),
        }
    }
}

enum Refusal {
    Invalid,
    Registry(TeamRegistryError),
    Code(&'static str),
}

impl From<TeamRegistryError> for Refusal {
    fn from(error: TeamRegistryError) -> Self {
        Self::Registry(error)
    }
}

type Answered = Result<Answer, Refusal>;
type Service = crate::conversation::application::ConversationService;

fn read<T: DeserializeOwned>(params: serde_json::Value) -> Result<T, Refusal> {
    let params = if params.is_null() { json!({}) } else { params };
    serde_json::from_value(params).map_err(|_| Refusal::Invalid)
}

fn group(id: &str) -> Result<GroupId, Refusal> {
    GroupId::new(id.to_owned()).map_err(|_| Refusal::Invalid)
}

fn owner_filter(id: Option<String>) -> Result<Option<GroupId>, Refusal> {
    id.as_deref().map(group).transpose()
}

fn request_entropy(caller: &ConversationCaller, kind: &str, request: &str) -> [u8; 10] {
    let digest = Sha256::new()
        .chain_update(caller.organization_id.as_str().as_bytes())
        .chain_update([0])
        .chain_update(caller.principal_id.as_str().as_bytes())
        .chain_update([0])
        .chain_update(kind.as_bytes())
        .chain_update([0])
        .chain_update(request.as_bytes())
        .finalize();
    let mut entropy = [0u8; 10];
    entropy.copy_from_slice(&digest[..10]);
    entropy
}

fn wire_mode(mode: ConversationApprovalMode) -> ApprovalMode {
    match mode {
        ConversationApprovalMode::Ask => ApprovalMode::Ask,
        ConversationApprovalMode::Auto => ApprovalMode::Auto,
        ConversationApprovalMode::Full => ApprovalMode::Full,
    }
}

fn stored_mode(mode: ApprovalMode) -> ConversationApprovalMode {
    match mode {
        ApprovalMode::Ask => ConversationApprovalMode::Ask,
        ApprovalMode::Auto => ConversationApprovalMode::Auto,
        ApprovalMode::Full => ConversationApprovalMode::Full,
    }
}

enum Target {
    Conversation(ConversationId),
    Channel(ChannelId),
}

async fn list_profiles(
    service: &Service,
    who: RegistryCaller<'_>,
    params: serde_json::Value,
) -> Answered {
    let params: ProfileListParams = read(params)?;
    let target = match (params.conversation_id, params.channel_id) {
        (None, None) => None,
        (Some(_), Some(_)) => return Err(Refusal::Invalid),
        (Some(conversation), None) => Some(Target::Conversation(
            ConversationId::new(&conversation).map_err(|_| Refusal::Invalid)?,
        )),
        (None, Some(channel)) => Some(Target::Channel(
            ChannelId::new(&channel).map_err(|_| Refusal::Invalid)?,
        )),
    };
    if let Some(target) = target {
        if params.owner_id.is_some() {
            return Err(Refusal::Invalid);
        }
        let listed = service
            .profiles_for(
                who,
                match &target {
                    Target::Conversation(id) => ProfileTarget::Conversation(id),
                    Target::Channel(id) => ProfileTarget::Channel(id),
                },
            )
            .await?;
        return Ok(Answer::Profiles(ProfileListResult {
            revision: listed.revision.get(),
            profiles: listed.profiles.into_iter().map(wire_profile).collect(),
            conversation_profile_id: listed.bound.map(|bound| bound.as_str().to_owned()),
        }));
    }
    let owner = owner_filter(params.owner_id)?;
    let (revision, listed) = service.list_profiles(who, owner.as_ref()).await?;
    Ok(Answer::Profiles(ProfileListResult {
        revision: revision.get(),
        profiles: listed.into_iter().map(wire_profile).collect(),
        conversation_profile_id: None,
    }))
}

fn wire_profile(listed: ListedProfile) -> WireProfile {
    let ListedProfile { profile, bound } = listed;
    WireProfile {
        profile_id: profile.id.as_str().to_owned(),
        owner_id: profile.owner.as_str().to_owned(),
        name: profile.name.as_str().to_owned(),
        agent: profile.agent.name().to_owned(),
        model: profile.model.as_str().to_owned(),
        approval_mode: wire_mode(profile.approval_mode),
        connector_ids: profile
            .connectors
            .iter()
            .map(|connector| connector.as_str().to_owned())
            .collect(),
        bound_conversations: bound,
    }
}

fn model_known(
    state: &ProductRouteState,
    agent: AgentId,
    model: &str,
) -> Result<(), TeamRegistryError> {
    let catalog = state
        .agents_listing()
        .ok_or(TeamRegistryError::Unavailable)?;
    let known = catalog.agents.iter().any(|option| {
        option.agent == agent.name() && option.models.iter().any(|listed| listed.model_id == model)
    });
    if known {
        Ok(())
    } else {
        Err(TeamRegistryError::Refused("profile_model_unknown"))
    }
}

async fn change_profile(
    state: &ProductRouteState,
    service: &Service,
    who: RegistryCaller<'_>,
    method: ProductMethod,
    params: serde_json::Value,
) -> Answered {
    let profile_id = |id: String| ProfileId::new(id).ok_or(Refusal::Invalid);
    let connector_id = |id: String| ConnectorId::new(id).ok_or(Refusal::Invalid);
    let mut creates = false;
    let mut now = Ok(());
    let (request, revision, change) = match method {
        ProductMethod::ProfileSave => {
            let params: ProfileSaveParams = read(params)?;
            let agent = AgentId::parse(&params.agent).ok_or(Refusal::Invalid)?;
            if !team_agent(agent) {
                return Err(Refusal::Code("profile_agent_unsupported"));
            }
            now = model_known(state, agent, &params.model);
            creates = params.profile_id.is_none();
            let id = match params.profile_id {
                Some(id) => profile_id(id)?,
                None => profile_id_from_entropy(request_entropy(
                    who.caller,
                    "profile",
                    &params.request_id,
                )),
            };
            let profile = AgentProfile {
                id,
                owner: group(&params.owner_id)?,
                name: ProfileName::new(params.name).ok_or(Refusal::Invalid)?,
                agent,
                model: ConversationModelId::new(params.model).map_err(|_| Refusal::Invalid)?,
                approval_mode: match params.approval_mode {
                    Some(mode) => stored_mode(mode),
                    None if creates => ConversationApprovalMode::Ask,
                    None => return Err(Refusal::Invalid),
                },
                connectors: Default::default(),
            };
            (
                params.request_id,
                params.revision,
                ProfileChange::Save(profile),
            )
        }
        ProductMethod::ProfileRemove => {
            let params: ProfileRemoveParams = read(params)?;
            let id = profile_id(params.profile_id)?;
            (
                params.request_id,
                params.revision,
                ProfileChange::Remove(id),
            )
        }
        ProductMethod::ProfileAttachConnector | ProductMethod::ProfileDetachConnector => {
            let params: ProfileConnectorParams = read(params)?;
            let id = profile_id(params.profile_id)?;
            let connector = connector_id(params.connector_id)?;
            let change = if method == ProductMethod::ProfileAttachConnector {
                ProfileChange::Attach(id, connector)
            } else {
                ProfileChange::Detach(id, connector)
            };
            (params.request_id, params.revision, change)
        }
        _ => return Err(Refusal::Invalid),
    };
    let profile = change.profile().as_str().to_owned();
    let applied = service
        .change_profile(who, Revision::new(revision), &request, change, creates, now)
        .await?;
    Ok(Answer::Profile(ProfileChangeResult {
        request_id: request,
        applied: applied.applied,
        revision: applied.revision.get(),
        profile_id: profile,
    }))
}

async fn hold(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
) -> Result<Option<AccessHold>, Refusal> {
    state
        .admission_hold(session.context().credential_id())
        .await
        .map_err(|_| Refusal::Registry(TeamRegistryError::Unavailable))
}

async fn list_connectors(
    state: &ProductRouteState,
    service: &Service,
    who: RegistryCaller<'_>,
    params: serde_json::Value,
) -> Answered {
    let params: ConnectorListParams = read(params)?;
    let owner = owner_filter(params.owner_id)?;
    let (revision, listed) = service.list_connectors(who, owner.as_ref()).await?;
    let mut connectors = Vec::with_capacity(listed.len());
    for listed in listed {
        let status = match state.mcp.team.as_ref() {
            Some(team) => {
                team.status(&who.caller.organization_id, &listed.connector)
                    .await
            }
            None if matches!(listed.connector.kind, ConnectorKind::RemoteMcp { .. }) => {
                TeamConnectorStatus::Unavailable
            }
            None => TeamConnectorStatus::NotRequired,
        };
        connectors.push(wire_connector(listed, status));
    }
    Ok(Answer::Connectors(ConnectorListResult {
        revision: revision.get(),
        connectors,
    }))
}

fn wire_connector(listed: ListedConnector, credential: TeamConnectorStatus) -> WireConnector {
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
    let (status, generation) = match credential {
        TeamConnectorStatus::Ready { generation } => (ConnectorStatus::Ready, Some(generation)),
        TeamConnectorStatus::NeedsConsent => (ConnectorStatus::NeedsConsent, None),
        TeamConnectorStatus::ConsentPending => (ConnectorStatus::ConsentPending, None),
        TeamConnectorStatus::NotRequired => (ConnectorStatus::NotRequired, None),
        TeamConnectorStatus::Unavailable => (ConnectorStatus::Unavailable, None),
    };
    WireConnector {
        connector_id: connector.id.as_str().to_owned(),
        owner_id: connector.owner.as_str().to_owned(),
        kind,
        name: connector.name.as_str().to_owned(),
        url,
        installation_id,
        status,
        generation,
        attached_to: attached_to
            .iter()
            .map(|profile| profile.as_str().to_owned())
            .collect(),
    }
}

async fn github_preflight(
    state: &ProductRouteState,
    service: &Service,
    session: &AuthenticatedSession,
    frame: &RequestFrame,
) -> Result<Option<ConnectorKind>, Refusal> {
    let Ok(params) = serde_json::from_value::<ConnectorCreateParams>(frame.params.clone()) else {
        return Ok(None);
    };
    let (WireKind::GithubApp, None, Some(installation)) =
        (params.kind, params.url.as_deref(), params.installation_id)
    else {
        return Ok(None);
    };
    let snapshot = ReadCurrentSession {
        access: state.access.as_ref(),
        clock: state.clock.as_ref(),
    }
    .execute(session)
    .await
    .map_err(|_| Refusal::Registry(TeamRegistryError::Unavailable))?;
    let caller = super::conversation::caller(session, frame.id.clone());
    let who = RegistryCaller {
        caller: &caller,
        role: snapshot.membership.role(),
    };
    let id =
        ConnectorId::from_entropy(request_entropy(who.caller, "connector", &params.request_id));
    if let Some(made) = service.connector_made(who, &id).await? {
        return Ok(Some(made.kind));
    }
    let owner = group(&params.owner_id)?;
    service
        .may_create_connector(who, &id, &owner, GITHUB_APP_KIND)
        .await?;
    github_installation(state, installation).await.map(Some)
}

async fn change_connector(
    state: &ProductRouteState,
    service: &Service,
    who: RegistryCaller<'_>,
    method: ProductMethod,
    params: serde_json::Value,
    held: Option<AccessHold>,
    verified: Result<Option<ConnectorKind>, Refusal>,
) -> Answered {
    let (request, revision, change) = match method {
        ProductMethod::ConnectorCreate => {
            let params: ConnectorCreateParams = read(params)?;
            let id = ConnectorId::from_entropy(request_entropy(
                who.caller,
                "connector",
                &params.request_id,
            ));
            let owner = group(&params.owner_id)?;
            let name = ConnectorName::new(params.name).ok_or(Refusal::Invalid)?;
            let kind = match (params.kind, params.url.as_deref(), params.installation_id) {
                (WireKind::RemoteMcp, Some(url), None) => {
                    ConnectorKind::remote_mcp(url).ok_or(Refusal::Code("connector_url_invalid"))?
                }
                (WireKind::GithubApp, None, Some(installation)) => match verified? {
                    Some(
                        kind @ ConnectorKind::GithubApp {
                            installation: checked,
                            ..
                        },
                    ) if checked == installation => kind,
                    _ => return Err(Refusal::Invalid),
                },
                _ => return Err(Refusal::Invalid),
            };
            let connector = TeamConnector {
                id,
                owner,
                kind,
                name,
            };
            (
                params.request_id,
                params.revision,
                ConnectorChange::Create(connector),
            )
        }
        ProductMethod::ConnectorRemove => {
            let params: ConnectorRefParams = read(params)?;
            let id = ConnectorId::new(params.connector_id).ok_or(Refusal::Invalid)?;
            (
                params.request_id,
                params.revision,
                ConnectorChange::Remove(id),
            )
        }
        _ => return Err(Refusal::Invalid),
    };
    let connector = change.connector().as_str().to_owned();
    let removed = match &change {
        ConnectorChange::Remove(id) => Some(id.clone()),
        ConnectorChange::Create(_) => None,
    };
    let team = state.mcp.team.as_ref();
    let applied = service
        .change_connector(who, Revision::new(revision), &request, change)
        .await;
    drop(held);
    let applied = applied?;
    if let (Some(id), Some(team)) = (removed, team) {
        let initiator = initiator(who);
        let mut attempts = 0;
        while let Err(error) = team
            .remove(&who.caller.organization_id, &id, &initiator)
            .await
        {
            attempts += 1;
            if attempts == REVOKE_ATTEMPTS {
                tracing::warn!(
                    ?error,
                    "a removed connector's credential is left to the sweep"
                );
                break;
            }
            crate::timer::clock::sleep(REVOKE_BACKOFF * attempts).await;
        }
    }
    Ok(Answer::Connector(ConnectorChangeResult {
        request_id: request,
        applied: applied.applied,
        revision: applied.revision.get(),
        connector_id: connector,
    }))
}

async fn connector_credential(
    state: &ProductRouteState,
    service: &Service,
    who: RegistryCaller<'_>,
    method: ProductMethod,
    params: serde_json::Value,
    held: Option<AccessHold>,
) -> Answered {
    let params: ConnectorRefParams = read(params)?;
    let id = ConnectorId::new(params.connector_id.clone()).ok_or(Refusal::Invalid)?;
    let revision = Revision::new(params.revision);
    let team = state
        .mcp
        .team
        .as_ref()
        .ok_or(Refusal::Registry(TeamRegistryError::Unavailable))?;
    let organization = &who.caller.organization_id;
    let initiator = initiator(who);
    let ticket = team.ticket();
    let connector = service.connector_to_manage(who, revision, &id).await?;
    if method == ProductMethod::ConnectorRevoke {
        let revoked = team
            .revoke_once(
                organization,
                &id,
                &initiator,
                &format!("{initiator}\u{1f}{}", params.request_id),
            )
            .await;
        drop(held);
        let revoked = revoked.map_err(|_| Refusal::Registry(TeamRegistryError::Unavailable))?;
        return Ok(Answer::Connector(ConnectorChangeResult {
            request_id: params.request_id,
            applied: revoked == TeamRevoke::Removed,
            revision: revision.get(),
            connector_id: params.connector_id,
        }));
    }
    drop(held);
    let answer = team
        .authorize(
            organization,
            &connector,
            &format!("{initiator}\u{1f}{}", params.request_id),
            ticket,
            &initiator,
        )
        .await
        .map_err(|refusal| Refusal::Code(refusal.code()))?;
    Ok(Answer::Authorized(match answer {
        TeamAuthorize::Ready { generation } => ConnectorAuthorizeResult {
            status: "ready".to_owned(),
            attempt_id: None,
            consent_url: None,
            deadline_ms: None,
            generation: Some(generation),
        },
        TeamAuthorize::NotRequired => ConnectorAuthorizeResult {
            status: "not_required".to_owned(),
            attempt_id: None,
            consent_url: None,
            deadline_ms: None,
            generation: None,
        },
        TeamAuthorize::PendingConsent {
            attempt_id,
            start_url,
            deadline_ms,
        } => ConnectorAuthorizeResult {
            status: "pending_consent".to_owned(),
            attempt_id: Some(attempt_id),
            consent_url: Some(start_url),
            deadline_ms: Some(deadline_ms),
            generation: None,
        },
    }))
}

async fn github_app(
    state: &ProductRouteState,
    service: &Service,
    who: RegistryCaller<'_>,
    method: ProductMethod,
    params: serde_json::Value,
) -> Answered {
    let registrations = state
        .mcp
        .github_app
        .as_ref()
        .ok_or(Refusal::Code("github_app_unavailable"))?;
    let register = match method {
        ProductMethod::GithubAppRegister => Some(read::<GithubAppRegisterParams>(params)?),
        _ => {
            read::<serde_json::Map<String, serde_json::Value>>(params)
                .ok()
                .filter(serde_json::Map::is_empty)
                .ok_or(Refusal::Invalid)?;
            None
        }
    };
    service.may_manage_github_app(who).await?;
    let registered = registrations
        .registry()
        .read()
        .await
        .map_err(|_| Refusal::Code("github_app_unavailable"))?;
    let Some(params) = register else {
        return Ok(Answer::GithubApp(match registered {
            Some(app) => GithubAppReadResult {
                registered: true,
                install_url: Some(registrations.site().install_url(&app.slug)),
                app_id: Some(app.app_id),
                slug: Some(app.slug),
                owner: Some(app.owner),
            },
            None => GithubAppReadResult {
                registered: false,
                app_id: None,
                slug: None,
                owner: None,
                install_url: None,
            },
        }));
    };
    if registered.is_some() {
        return Ok(Answer::GithubAppRegister(GithubAppRegisterResult {
            status: "registered".to_owned(),
            start_url: None,
            deadline_ms: None,
        }));
    }
    let begun = registrations
        .begin(
            crate::github::application::Initiated {
                organization_id: who.caller.organization_id.as_str().to_owned(),
                initiator: initiator(who),
                request: params.request_id,
            },
            params.github_organization,
            state.clock.unix_milliseconds(),
        )
        .ok_or(Refusal::Invalid)?;
    Ok(Answer::GithubAppRegister(GithubAppRegisterResult {
        status: "pending".to_owned(),
        start_url: Some(begun.start_url),
        deadline_ms: Some(begun.deadline_ms),
    }))
}

async fn github_installation(
    state: &ProductRouteState,
    installation: u64,
) -> Result<ConnectorKind, Refusal> {
    use crate::github::application::InstallationFailure;
    let (Some(registrations), Some(tokens)) = (
        state.mcp.github_app.as_ref(),
        state.mcp.github_tokens.as_ref(),
    ) else {
        return Err(Refusal::Code("github_app_unavailable"));
    };
    let facts = tokens.installation(installation).await.map_err(|failure| {
        Refusal::Code(match failure {
            InstallationFailure::NotRegistered => "github_app_not_registered",
            InstallationFailure::UnknownInstallation => "github_installation_unknown",
            InstallationFailure::Unavailable => "github_app_unavailable",
        })
    })?;
    let host = registrations
        .site()
        .git_host()
        .ok_or(Refusal::Code("github_app_unavailable"))?;
    Ok(ConnectorKind::GithubApp {
        app: facts.app_id,
        installation,
        host,
    })
}
