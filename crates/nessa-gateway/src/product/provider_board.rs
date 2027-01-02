mod ready;

use self::ready::{Content, Seen, Unmoved};
pub(super) use self::ready::{Delivers, Ready, Ticket};
use super::issue_access::requested_owner;
use super::provider_connection::ProviderConnection;
use super::provider_probe::{guarded, project_admission, Purpose};
use super::socket::admit_now;
use super::state::ProductRouteState;
use crate::providers::{
    board::{DiscussKey, Job, MirrorJob, Open, Scope, Withheld},
    mcp::{MirrorAudit, MirrorOutcome},
    ClosePhase, McpSource, Note, Probe, SyncPhase,
};
use nessa_auth::application::{ports::AccessSnapshot, session::AuthenticatedSession};
use nessa_contract_work::shapes::{
    IssueProvidersCloseIssueParams, IssueSyncStatus, IssuesSyncSourceParams, ProviderBoard,
    ProviderCloseOutcome, ProviderIssueDiscussion,
};
use nessa_issues::application::{provider::Binding, MirrorBinding};
use nessa_issues_wire::sync_status;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Weak;
use uuid::Uuid;

const UNAVAILABLE: &str = "unavailable";
enum ResultView {
    Synced(IssueSyncStatus),
    Closed(ProviderCloseOutcome),
    Read(Content, Box<Seen>),
}

fn mirror_binding(binding: &Binding) -> MirrorBinding {
    MirrorBinding {
        owner: binding.owner.clone(),
        project: binding.project.clone(),
        registration: binding.registration.to_string(),
        version: binding.version,
    }
}

struct Attempt {
    operation: Uuid,
    begun: AtomicBool,
}

impl Attempt {
    fn new(operation: Uuid) -> Self {
        Self {
            operation,
            begun: AtomicBool::new(false),
        }
    }
}

async fn execute(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    id: &str,
    params: &Value,
    method: &'static str,
    attempt: &Attempt,
    socket: Option<(&Weak<ProviderConnection>, u64)>,
) -> Result<ResultView, &'static str> {
    let Attempt { operation, begun } = attempt;
    let operation = *operation;
    let probe = state.probe_for(session).ok_or(UNAVAILABLE)?;
    let bound = probe
        .binding
        .as_ref()
        .filter(|b| b.durable)
        .ok_or(UNAVAILABLE)?;
    let version = params["ifSourceRevision"]
        .as_u64()
        .ok_or("invalid_request")?;
    let mut expected = json!({"projectId":bound.project.as_str(),"ifSourceRevision":version});
    let open = match (
        params["providerReviewsFor"].as_str(),
        params["providerDiscussionFor"].as_str(),
    ) {
        _ if method != nessa_contract_work::methods::names::ISSUES_LIST => None,
        (Some(issue), None) => {
            expected["providerReviewsFor"] = json!(issue);
            Some(Open::Reviews(issue.to_owned()))
        }
        (None, Some(issue)) => {
            expected["providerDiscussionFor"] = json!(issue);
            Some(Open::Discussion(issue.to_owned()))
        }
        _ => None,
    };
    let close = if method == nessa_contract_work::methods::names::ISSUE_PROVIDERS_CLOSE_ISSUE {
        let request = serde_json::from_value::<IssueProvidersCloseIssueParams>(params.clone())
            .map_err(|_| "invalid_request")?;
        expected["issueId"] = json!(request.issue_id);
        expected["closeToken"] = json!(request.close_token);
        Some(request)
    } else {
        None
    };
    if params != &expected {
        return Err("invalid_request");
    }
    let binding = Binding {
        owner: requested_owner(session, None).ok_or("not_allowed")?,
        project: bound.project.clone(),
        registration: bound.registration,
        version,
    };
    let purpose = Purpose::Board(
        version,
        binding.registration,
        if matches!(open, Some(Open::Reviews(_))) {
            nessa_contract_sessions::methods::names::CHANGES_LIST
        } else {
            method
        },
    );
    let sources = state
        .issues
        .as_ref()
        .and_then(|s| s.sources())
        .ok_or(UNAVAILABLE)?;
    let (_, initial) = project_admission(state, session, id, &binding.project, purpose).await?;
    let initial = initial.ok_or("not_allowed")?;
    if socket.is_some_and(|(_, revision)| revision != initial.revision) {
        return Err("not_allowed");
    }
    if let Some(source) = &probe.mcp {
        let run = McpRun {
            state,
            session,
            id,
            probe,
            source,
            binding: &binding,
            purpose,
            initial: &initial,
            begun,
        };
        return run.execute(method, open, operation).await;
    }
    let before = sources
        .checkpoint(binding.clone())
        .await
        .map_err(|_| UNAVAILABLE)?;
    let mut job = if let Some(request) = &close {
        Job::close(probe, &before, request).map_err(|_| UNAVAILABLE)?
    } else if method == nessa_contract_work::methods::names::ISSUES_SYNC_SOURCE {
        Job::Poll {
            cursor: before.cursor.clone(),
            credential: session.context().credential_id().as_str().to_owned(),
        }
    } else {
        if before.cursor.is_none() {
            return Err(UNAVAILABLE);
        }
        Job::Read(before.clone(), open)
    };
    let authorize = || async {
        let (caller, snapshot) = project_admission(state, session, id, &binding.project, purpose)
            .await
            .ok()?;
        if snapshot?.revision != initial.revision
            || sources.checkpoint(binding.clone()).await.ok()? != before
        {
            return None;
        }
        if close.is_some() {
            socket?
                .0
                .upgrade()
                .filter(|connection| connection.is_open())?;
        }
        begun.store(true, Ordering::Release);
        Some(caller)
    };
    let dispatched = AtomicBool::new(false);
    let fence = |mutate: bool| {
        let (close, binding, initial, before, dispatched) =
            (&close, &binding, &initial, &before, &dispatched);
        async move {
            let request = close.as_ref()?;
            let (access, steady) =
                guarded(state, session, id, &binding.project, purpose, Some(initial))
                    .await
                    .ok()?;
            let turn = sources
                .making(binding.owner.clone(), binding.project.clone())
                .await;
            if sources.checkpoint(binding.clone()).await.ok()? != *before {
                return None;
            }
            probe
                .note(
                    operation,
                    session,
                    Note::Close(if mutate {
                        ClosePhase::Pending(request.close_token.clone())
                    } else {
                        ClosePhase::Receipt(request.close_token.clone())
                    }),
                    state.clock.as_ref(),
                )
                .await
                .ok()?;
            authorize().await?;
            dispatched.store(true, Ordering::Release);
            Some((access, steady, turn))
        }
    };
    let ran = probe
        .run(
            session,
            state.clock.as_ref(),
            authorize(),
            async {
                admit_now(
                    state,
                    session,
                    nessa_contract_work::methods::names::ISSUE_PROVIDERS_CHECK,
                )
                .await
                .ok()
            },
            &mut job,
            Some(Scope {
                operation,
                fence: &|mutate| Box::pin(fence(mutate)),
                admitted: &|| Box::pin(async { authorize().await.is_some() }),
            }),
        )
        .await;
    if dispatched.load(Ordering::Acquire) && !matches!(ran, Ok(Some(_))) {
        return Ok(ResultView::Closed(ProviderCloseOutcome::Unknown));
    }
    let permit = ran.map_err(|_| UNAVAILABLE)?.ok_or(UNAVAILABLE)?;
    if let Job::Closed(outcome) = job {
        return Ok(ResultView::Closed(outcome));
    }
    if let Job::Revoked = job {
        return Err("not_allowed");
    }
    if let Job::Cards(issues) = job {
        let board = ProviderBoard {
            source_revision: version,
            more: before.more,
            issues,
        };
        let seen = Seen {
            binding,
            purpose,
            access: initial,
            checkpoint: Unmoved::Checkpoint(before),
            permit: Some(permit),
        };
        return Ok(ResultView::Read(Content::Read(board), Box::new(seen)));
    }
    let _guards = guarded(
        state,
        session,
        id,
        &binding.project,
        purpose,
        Some(&initial),
    )
    .await?;
    let _turn = sources
        .making(binding.owner.clone(), binding.project.clone())
        .await;
    match job {
        Job::Page(page) => {
            sources
                .apply_page(binding.clone(), before, page)
                .await
                .map_err(|_| UNAVAILABLE)?;
            let view = sources
                .view(binding.owner, binding.project)
                .await
                .map_err(|_| UNAVAILABLE)?;
            Ok(ResultView::Synced(sync_status(&view)))
        }
        _ => Err(UNAVAILABLE),
    }
}

struct McpRun<'a> {
    state: &'a ProductRouteState,
    session: &'a AuthenticatedSession,
    id: &'a str,
    probe: &'a Probe,
    source: &'a McpSource,
    binding: &'a Binding,
    purpose: Purpose,
    initial: &'a AccessSnapshot,
    begun: &'a AtomicBool,
}

impl McpRun<'_> {
    async fn execute(
        &self,
        method: &'static str,
        open: Option<Open>,
        operation: Uuid,
    ) -> Result<ResultView, &'static str> {
        let sources = self
            .state
            .issues
            .as_ref()
            .and_then(|s| s.sources())
            .ok_or(UNAVAILABLE)?;
        let opened = match open {
            None => None,
            Some(Open::Discussion(issue)) => Some(issue),
            Some(Open::Reviews(_)) => return Err(UNAVAILABLE),
        };
        let listing = method == nessa_contract_work::methods::names::ISSUES_LIST;
        if !listing && method != nessa_contract_work::methods::names::ISSUES_SYNC_SOURCE {
            return Err(UNAVAILABLE);
        }
        let discuss = match &opened {
            None => None,
            Some(issue) => {
                let issue = nessa_issues::domain::IssueId::new(issue).map_err(|_| UNAVAILABLE)?;
                let link = self
                    .source
                    .journal
                    .mirror_link(mirror_binding(self.binding), issue)
                    .await
                    .map_err(|_| UNAVAILABLE)?
                    .filter(|link| link.shared)
                    .ok_or("not_allowed")?;
                Some(DiscussKey {
                    scope: link.scope,
                    handle: link.handle,
                    version: link.version,
                })
            }
        };
        let (audit, discussion) = self.run(listing, discuss, operation).await?;
        if !listing || audit.outcome == MirrorOutcome::Revoked {
            self.record(audit.outcome).await?;
        }
        if listing {
            let revoked = audit.outcome == MirrorOutcome::Revoked;
            if revoked && opened.is_some() {
                return Err("not_allowed");
            }
            if !revoked && audit.outcome != MirrorOutcome::Complete {
                return Err(UNAVAILABLE);
            }
            let mirrored = Content::Mirrored {
                opened,
                discussion,
                revoked,
            };
            let seen = Seen {
                binding: self.binding.clone(),
                purpose: self.purpose,
                access: Box::new(self.initial.clone()),
                checkpoint: Unmoved::Mirrors,
                permit: None,
            };
            return Ok(ResultView::Read(mirrored, Box::new(seen)));
        }
        match audit.outcome {
            MirrorOutcome::Complete | MirrorOutcome::Paging => {}
            MirrorOutcome::Revoked => return Err("not_allowed"),
            MirrorOutcome::SourceMoved => return Err("revision_moved"),
            MirrorOutcome::Unavailable => return Err(UNAVAILABLE),
        }
        let view = sources
            .view(self.binding.owner.clone(), self.binding.project.clone())
            .await
            .map_err(|_| UNAVAILABLE)?;
        Ok(ResultView::Synced(sync_status(&view)))
    }

    async fn record(&self, outcome: MirrorOutcome) -> Result<(), &'static str> {
        let Some(outcome) = outcome.recorded() else {
            return Ok(());
        };
        let issues = self.state.issues.as_ref().ok_or(UNAVAILABLE)?;
        match self
            .source
            .mirrors
            .mirror_synced(mirror_binding(self.binding), outcome, issues.now_millis())
            .await
        {
            Ok(Ok(())) => {}
            Ok(Err(_)) => return Err("revision_moved"),
            Err(_) => return Err(UNAVAILABLE),
        }
        if let Some(sources) = issues.sources() {
            sources.mirrors_changed(&self.binding.owner, &self.binding.project);
        }
        Ok(())
    }

    async fn run(
        &self,
        check_only: bool,
        discuss: Option<DiscussKey>,
        operation: Uuid,
    ) -> Result<
        (
            MirrorAudit,
            Option<Result<ProviderIssueDiscussion, Withheld>>,
        ),
        &'static str,
    > {
        let mut job = Job::Mirror(Box::new(MirrorJob {
            binding: mirror_binding(self.binding),
            at: self.state.issues.as_ref().ok_or(UNAVAILABLE)?.now_millis(),
            check_only,
            audit: None,
            discuss,
            discussion: None,
        }));
        let authorize = || async {
            let (caller, snapshot) = project_admission(
                self.state,
                self.session,
                self.id,
                &self.binding.project,
                self.purpose,
            )
            .await
            .ok()?;
            if snapshot?.revision != self.initial.revision {
                return None;
            }
            self.begun.store(true, Ordering::Release);
            Some(caller)
        };
        let ran = self
            .probe
            .run(
                self.session,
                self.state.clock.as_ref(),
                authorize(),
                async {
                    admit_now(
                        self.state,
                        self.session,
                        nessa_contract_work::methods::names::ISSUE_PROVIDERS_CHECK,
                    )
                    .await
                    .ok()
                },
                &mut job,
                Some(Scope {
                    operation,
                    fence: &|_| Box::pin(async { None }),
                    admitted: &|| Box::pin(async { authorize().await.is_some() }),
                }),
            )
            .await;
        let (audit, discussion) = match job {
            Job::Mirror(mirror) => (mirror.audit, mirror.discussion),
            _ => (None, None),
        };
        if audit
            .as_ref()
            .is_some_and(|audit| audit.opened + audit.followed + audit.withdrawn > 0)
        {
            if let Some(sources) = self.state.issues.as_ref().and_then(|s| s.sources()) {
                sources.mirrors_changed(&self.binding.owner, &self.binding.project);
            }
        }
        if let Some(audit) = &audit {
            self.probe
                .note(
                    operation,
                    self.session,
                    Note::Mirrors(audit.clone()),
                    self.state.clock.as_ref(),
                )
                .await
                .map_err(|_| UNAVAILABLE)?;
        }
        ran.map_err(|_| UNAVAILABLE)?.ok_or(UNAVAILABLE)?;
        Ok((audit.ok_or(UNAVAILABLE)?, discussion))
    }
}

pub(super) struct NotDone {
    pub(super) code: &'static str,
    pub(super) may_have_happened: bool,
}

impl NotDone {
    pub(super) fn before(code: &'static str) -> Self {
        Self {
            code,
            may_have_happened: false,
        }
    }

    pub(super) fn during(code: &'static str) -> Self {
        Self {
            code,
            may_have_happened: true,
        }
    }
}

pub(super) async fn sync(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: &str,
    params: &IssuesSyncSourceParams,
) -> Result<IssueSyncStatus, NotDone> {
    let tasks = state.tasks.clone();
    let state = state.clone();
    let session = session.clone();
    let id = frame.to_owned();
    let params = serde_json::to_value(params).map_err(|_| NotDone::before(UNAVAILABLE))?;
    let (reply, result) = tokio::sync::oneshot::channel();
    tasks.spawn_future(nessa_telemetry::Run::here().carry(async move {
        let outcome = async {
            let probe = state
                .probe_for(&session)
                .ok_or(NotDone::before(UNAVAILABLE))?;
            let operation = Uuid::new_v4();
            let journal =
                |phase| probe.note(operation, &session, Note::Sync(phase), state.clock.as_ref());
            let started = journal(SyncPhase::Started).await;
            started.map_err(|_| NotDone::before(UNAVAILABLE))?;
            let attempt = Attempt::new(operation);
            let result = execute(
                &state,
                &session,
                &id,
                &params,
                nessa_contract_work::methods::names::ISSUES_SYNC_SOURCE,
                &attempt,
                None,
            )
            .await;
            let not_done = |code| NotDone {
                code,
                may_have_happened: attempt.begun.load(Ordering::Acquire),
            };
            let phase = if matches!(result, Ok(ResultView::Synced(_))) {
                SyncPhase::Committed
            } else {
                SyncPhase::Unconfirmed
            };
            let journaled = journal(phase).await;
            journaled.map_err(|_| not_done(UNAVAILABLE))?;
            match result.map_err(not_done)? {
                ResultView::Synced(status) => Ok(status),
                _ => Err(not_done(UNAVAILABLE)),
            }
        }
        .await;
        let _ = reply.send(outcome);
    }));
    result.await.map_err(|_| NotDone::during(UNAVAILABLE))?
}

pub(super) async fn close(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: &str,
    params: &IssueProvidersCloseIssueParams,
    connection: Weak<ProviderConnection>,
    revision: u64,
) -> Result<ProviderCloseOutcome, NotDone> {
    let tasks = state.tasks.clone();
    let state = state.clone();
    let session = session.clone();
    let id = frame.to_owned();
    let params = serde_json::to_value(params).map_err(|_| NotDone::before(UNAVAILABLE))?;
    let (reply, result) = tokio::sync::oneshot::channel();
    tasks.spawn_future(async move {
        let outcome = async {
            let probe = state
                .probe_for(&session)
                .ok_or(NotDone::before(UNAVAILABLE))?;
            let operation = Uuid::new_v4();
            let record = |phase| {
                probe.note(
                    operation,
                    &session,
                    Note::Close(phase),
                    state.clock.as_ref(),
                )
            };
            let started = record(ClosePhase::Started).await;
            started.map_err(|_| NotDone::before(UNAVAILABLE))?;
            let result = execute(
                &state,
                &session,
                &id,
                &params,
                nessa_contract_work::methods::names::ISSUE_PROVIDERS_CLOSE_ISSUE,
                &Attempt::new(operation),
                Some((&connection, revision)),
            )
            .await;
            let phase = match &result {
                Ok(ResultView::Closed(outcome)) => ClosePhase::Finished(*outcome),
                _ => ClosePhase::Denied,
            };
            let recorded = record(phase).await;
            recorded.map_err(|_| NotDone {
                code: UNAVAILABLE,
                may_have_happened: result.is_ok(),
            })?;
            match result.map_err(NotDone::before)? {
                ResultView::Closed(outcome) => Ok(outcome),
                _ => Err(NotDone::before(UNAVAILABLE)),
            }
        }
        .await;
        let _ = reply.send(outcome);
    });
    result.await.map_err(|_| NotDone::during(UNAVAILABLE))?
}
