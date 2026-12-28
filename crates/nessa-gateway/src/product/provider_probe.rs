use super::issue_access::{board_access, project_allowed, requested_owner, BoardAccess};
use super::provider_board::NotDone;
use super::socket::{admit_action, admit_now, current_identity, Standing};
use super::state::ProductRouteState;
use crate::providers::{Probe, ProbeError};
use nessa_auth::application::owner_moves::OwnersSteady;
use nessa_auth::application::ports::{AccessHold, AccessSnapshot};
use nessa_auth::application::session::AuthenticatedSession;
use nessa_issues::application::provider::ProviderAction;
use nessa_issues::application::{SourceKind, SourceState};
use nessa_issues::domain::ProjectId;
use nessa_product_values::SharedRefusal;

async fn admitted(
    state: &ProductRouteState,
    probe: &Probe,
    session: &AuthenticatedSession,
    request: &str,
    expected: Option<u64>,
) -> Result<(AuthenticatedSession, Option<Box<AccessSnapshot>>), &'static str> {
    let Some(binding) = &probe.binding else {
        return admit_now(
            state,
            session,
            nessa_contract_work::methods::names::ISSUE_PROVIDERS_CHECK,
        )
        .await
        .map(|caller| (caller, None));
    };
    let purpose = expected.map_or(Purpose::Probe, Purpose::Select);
    project_admission(state, session, request, &binding.project, purpose).await
}

#[derive(Clone, Copy)]
pub(super) enum Purpose {
    Board(u64, uuid::Uuid, &'static str),
    Probe,
    Select(u64),
    Release(u64),
}

pub(super) fn admitted_actions(purpose: Purpose) -> Vec<&'static str> {
    let mut actions = Vec::new();
    if !matches!(purpose, Purpose::Release(_)) {
        actions.push(nessa_contract_work::methods::names::ISSUE_PROVIDERS_CHECK);
    }
    actions.push(nessa_contract_work::methods::names::ISSUES_SET_SOURCE);
    if let Purpose::Board(_, _, method) = purpose {
        actions.push(method);
        if matches!(
            method,
            nessa_contract_sessions::methods::names::CHANGES_LIST
                | nessa_contract_work::methods::names::ISSUE_PROVIDERS_CLOSE_ISSUE
        ) {
            actions.push(nessa_contract_work::methods::names::ISSUES_LIST);
        }
    }
    actions
}

pub(super) async fn project_admission(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    request: &str,
    project: &ProjectId,
    purpose: Purpose,
) -> Result<(AuthenticatedSession, Option<Box<AccessSnapshot>>), &'static str> {
    let (current, Standing::Registry(before)) = current_identity(state, session)
        .await
        .map_err(super::socket::admission_code)?
    else {
        return Err("not_allowed");
    };
    let action = nessa_contract_work::methods::names::ISSUES_SET_SOURCE;
    for method in admitted_actions(purpose) {
        admit_action(state, &current, method).await?;
    }
    let owner = requested_owner(&current, None).ok_or("not_allowed")?;
    let service = state.issues.as_ref().ok_or("unavailable")?;
    let Some(BoardAccess::Owner) =
        board_access(service, &current, &owner, action).map_err(|_| "busy")?
    else {
        return Err("not_allowed");
    };
    if !project_allowed(
        state,
        &current,
        request,
        &owner,
        BoardAccess::Owner,
        project,
    )
    .await
    .map_err(|_| "busy")?
    {
        return Err("not_allowed");
    }
    if let Purpose::Board(
        version,
        registration,
        method @ (nessa_contract_sessions::methods::names::CHANGES_LIST
        | nessa_contract_work::methods::names::ISSUE_PROVIDERS_CLOSE_ISSUE),
    ) = purpose
    {
        let context = current.context();
        let binding = nessa_issues::application::provider::Binding {
            owner: owner.clone(),
            project: project.clone(),
            registration,
            version,
        };
        let action = if method == nessa_contract_work::methods::names::ISSUE_PROVIDERS_CLOSE_ISSUE {
            ProviderAction::Close
        } else {
            ProviderAction::Reviews
        };
        if !service
            .admits_provider(
                context.organization_id(),
                context.principal_id(),
                &binding,
                action,
            )
            .map_err(|_| "busy")?
        {
            return Err("not_allowed");
        }
    }
    let sources = service.sources().ok_or("unavailable")?;
    let view = sources
        .view(owner, project.clone())
        .await
        .map_err(|_| "busy")?;
    match purpose {
        Purpose::Board(version, registration, _) => {
            if view.state != SourceState::Armed
                || view.kind.mirrored_by() != Some(registration.to_string())
                || view.row.as_ref().map(|row| row.version) != Some(version)
            {
                return Err("revision_moved");
            }
        }
        Purpose::Probe if view.row.is_some() => return Err("busy"),
        Purpose::Probe => {}
        Purpose::Release(version) | Purpose::Select(version) => {
            if view.row.as_ref().map_or(0, |row| row.version) != version {
                return Err("revision_moved");
            }
            if view.state != SourceState::Armed
                || matches!(view.kind, SourceKind::Github(_))
                || (matches!(purpose, Purpose::Release(_))
                    && !matches!(view.kind, SourceKind::Provider(_)))
            {
                return Err("busy");
            }
        }
    }
    let (latest, Standing::Registry(after)) = current_identity(state, &current)
        .await
        .map_err(super::socket::admission_code)?
    else {
        return Err("not_allowed");
    };
    if before.revision != after.revision {
        return Err("busy");
    }
    Ok((latest, Some(after)))
}

pub(super) struct NotKnown;

pub(super) async fn available(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    request: &str,
    project: &ProjectId,
    view: &nessa_issues::application::SourceView,
) -> Result<Option<String>, NotKnown> {
    let bound = state.probe_for(session).and_then(|probe| {
        let binding = probe.binding.as_ref();
        binding.filter(|b| b.durable && b.project == *project)
    });
    let Some(bound) = bound else {
        return Ok(None);
    };
    let version = view.row.as_ref().map_or(0, |row| row.version);
    let purpose = match view.kind {
        SourceKind::Nessa => Purpose::Select(version),
        SourceKind::Provider(id) if id == bound.registration => Purpose::Board(
            version,
            id,
            nessa_contract_work::methods::names::ISSUES_SYNC_SOURCE,
        ),
        _ => return Ok(None),
    };
    let admitted = async {
        let (caller, _) = project_admission(state, session, request, project, purpose).await?;
        for method in [
            nessa_contract_work::methods::names::ISSUES_SYNC_SOURCE,
            nessa_contract_work::methods::names::ISSUES_LIST,
        ] {
            admit_action(state, &caller, method).await?;
        }
        Ok::<_, &'static str>(())
    };
    match admitted.await {
        Ok(()) => Ok(Some(bound.provider_id.clone())),
        Err(code) if SharedRefusal::passes(code) => Err(NotKnown),
        Err(_) => Ok(None),
    }
}

pub(super) async fn standing(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
) -> Option<Box<AccessSnapshot>> {
    match current_identity(state, session).await {
        Ok((_, Standing::Registry(snapshot))) => Some(snapshot),
        _ => None,
    }
}

pub(super) async fn check(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    request: &str,
    probe: std::sync::Arc<Probe>,
    expected: Option<u64>,
) -> Result<Option<(AccessHold, OwnersSteady)>, NotDone> {
    let (reply, attempt) = tokio::sync::oneshot::channel();
    {
        let probe = probe.clone();
        let tasks = state.tasks.clone();
        let state = state.clone();
        let session = session.clone();
        let id = request.to_owned();
        tasks.spawn_future(async move {
            let mut launch = None;
            let mut asked = false;
            let outcome = probe
                .attempt(
                    &session,
                    state.clock.as_ref(),
                    expected.is_some(),
                    async {
                        let (caller, snapshot) = admitted(&state, &probe, &session, &id, expected)
                            .await
                            .ok()?;
                        launch = snapshot;
                        asked = true;
                        Some(caller)
                    },
                    async {
                        admit_now(
                            &state,
                            &session,
                            nessa_contract_work::methods::names::ISSUE_PROVIDERS_CHECK,
                        )
                        .await
                        .ok()
                    },
                )
                .await;
            let _ = reply.send((outcome, launch, asked));
        });
    }
    let (outcome, launch, may_have_happened) =
        attempt.await.map_err(|_| NotDone::during("busy"))?;
    let not_done = |code| NotDone {
        code,
        may_have_happened,
    };
    let readable = match outcome {
        Ok(readable) => readable,
        Err(ProbeError::Audit) => return Err(not_done("audit_unavailable")),
        Err(ProbeError::Busy) => return Err(not_done("busy")),
    };
    if let Some(version) = expected.filter(|_| readable) {
        let binding = probe.binding.as_ref().ok_or(not_done("not_allowed"))?;
        let launch = launch.ok_or(not_done("not_allowed"))?;
        return guarded(
            state,
            session,
            request,
            &binding.project,
            Purpose::Select(version),
            Some(&launch),
        )
        .await
        .map(Some)
        .map_err(not_done);
    }
    let caller = admitted(state, &probe, session, request, expected).await;
    let (caller, _) = caller.map_err(not_done)?;
    if readable && probe.matches(&caller) {
        Ok(None)
    } else {
        Err(not_done("busy"))
    }
}

pub(super) async fn guarded(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    request: &str,
    project: &ProjectId,
    purpose: Purpose,
    launch: Option<&AccessSnapshot>,
) -> Result<(AccessHold, OwnersSteady), &'static str> {
    let access = state
        .admission_hold(session.context().credential_id())
        .await
        .map_err(|error| {
            if error.is_momentary() {
                "busy"
            } else {
                "not_allowed"
            }
        })?
        .ok_or("unavailable")?;
    if launch.is_some() && !unchanged(launch, &access.snapshot) {
        return Err("not_allowed");
    }
    let steady = state.owner_moves().steady().await;
    let (caller, current) = project_admission(state, session, request, project, purpose).await?;
    if !unchanged(current.as_deref(), &access.snapshot)
        || requested_owner(&caller, None) != requested_owner(session, None)
    {
        return Err("not_allowed");
    }
    Ok((access, steady))
}

fn unchanged(snapshot: Option<&AccessSnapshot>, held: &AccessSnapshot) -> bool {
    snapshot == Some(held)
}
