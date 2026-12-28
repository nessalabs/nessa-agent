use super::issue_access::requested_owner;
use super::provider_probe::{admitted_actions, project_admission, Purpose};
use super::socket::admit_now;
use super::state::ProductRouteState;
use crate::providers::github_host::BuiltInGithub;
use crate::providers::slot_reads::{Offered, PageJob, SlotJob, SlotKey};
use crate::providers::slots::{
    CommentOutcome, ProviderSlots, ReactOutcome, ReactionTarget, SlotError, SlotFuture, SlotLink,
    SlotName, SlotPage, SlotWriter,
};
use crate::providers::writes::{ProviderWrite, WriteDecision, WriteOutcome, WriteRefusal};
use crate::providers::Probe;
use futures_util::future::BoxFuture;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_auth::domain::Owner;
use nessa_issues::application::{MirrorBinding, SourceKind, SourceState, WriteAct};
use nessa_issues::domain::{IssueId, ProjectId};

use std::sync::{Mutex, PoisonError};
use uuid::Uuid;

#[derive(Clone, Copy)]
enum Runner<'c> {
    Probe(&'c Probe),
    Github(&'c BuiltInGithub),
}

pub(super) struct McpSlots<'c> {
    state: &'c ProductRouteState,
    session: &'c AuthenticatedSession,
    request: &'c str,
    probe: Option<(&'c Probe, Uuid)>,
    github: Option<&'c BuiltInGithub>,
    linked: Mutex<Option<(MirrorBinding, Offered, Runner<'c>)>>,
}

impl<'c> McpSlots<'c> {
    pub(super) fn for_session(
        state: &'c ProductRouteState,
        session: &'c AuthenticatedSession,
        request: &'c str,
    ) -> Option<Self> {
        let probe = state.probe_for(session).and_then(|probe| {
            probe.mcp.as_ref()?;
            let registration = probe
                .binding
                .as_ref()
                .filter(|bound| bound.durable)?
                .registration;
            Some((probe.as_ref(), registration))
        });
        let github = state.github_provider.as_deref();
        (probe.is_some() || github.is_some()).then_some(Self {
            state,
            session,
            request,
            probe,
            github,
            linked: Mutex::new(None),
        })
    }

    fn linked(&self) -> Option<(MirrorBinding, Offered, Runner<'c>)> {
        self.linked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn hold(&self, linked: Option<(MirrorBinding, Offered, Runner<'c>)>) {
        *self.linked.lock().unwrap_or_else(PoisonError::into_inner) = linked;
    }

    async fn admission(
        &self,
        binding: &MirrorBinding,
        method: &'static str,
    ) -> Result<AuthenticatedSession, &'static str> {
        let registration = Uuid::parse_str(&binding.registration).map_err(|_| "unavailable")?;
        let purpose = Purpose::Board(binding.version, registration, method);
        project_admission(
            self.state,
            self.session,
            self.request,
            &binding.project,
            purpose,
        )
        .await
        .map(|(caller, _)| caller)
    }

    async fn admitted(
        &self,
        binding: &MirrorBinding,
        method: &'static str,
    ) -> Option<AuthenticatedSession> {
        self.admission(binding, method).await.ok()
    }

    async fn read(
        &self,
        runner: Runner<'c>,
        binding: &MirrorBinding,
        job: SlotJob,
    ) -> Result<SlotJob, SlotError> {
        match runner {
            Runner::Probe(probe) => probe
                .slot_read(
                    self.session,
                    self.state.clock.as_ref(),
                    self.admitted(
                        binding,
                        nessa_contract_work::methods::names::ISSUES_OPEN_SLOT,
                    ),
                    async {
                        admit_now(
                            self.state,
                            self.session,
                            nessa_contract_work::methods::names::ISSUE_PROVIDERS_CHECK,
                        )
                        .await
                        .ok()
                    },
                    job,
                )
                .await
                .ok_or(SlotError::Unavailable),
            Runner::Github(github) => {
                self.admission(
                    binding,
                    nessa_contract_work::methods::names::ISSUES_OPEN_SLOT,
                )
                .await
                .map_err(refusal)?;
                let again = async {
                    self.admission(
                        binding,
                        nessa_contract_work::methods::names::ISSUES_OPEN_SLOT,
                    )
                    .await
                    .is_ok()
                };
                Ok(github.slot_read(&binding.owner, again, job).await)
            }
        }
    }

    async fn binding(
        &self,
        owner: &Owner,
        project: &ProjectId,
        version: u64,
    ) -> Option<(MirrorBinding, Runner<'c>)> {
        let own = requested_owner(self.session, None)?;
        if &own != owner {
            return None;
        }
        let sources = self.state.issues.as_ref()?.sources()?;
        let view = sources.view(own.clone(), project.clone()).await.ok()?;
        view.row.as_ref().filter(|row| row.version == version)?;
        if view.state != SourceState::Armed {
            return None;
        }
        let registration = view.kind.mirrored_by()?;
        let runner = match (&view.kind, self.probe, self.github) {
            (SourceKind::Github(_), _, Some(github)) => Runner::Github(github),
            (SourceKind::Provider(bound), Some((probe, configured)), _)
                if *bound == configured
                    && probe
                        .binding
                        .as_ref()
                        .is_some_and(|binding| &binding.project == project) =>
            {
                Runner::Probe(probe)
            }
            _ => return None,
        };
        Some((
            MirrorBinding {
                owner: own,
                project: project.clone(),
                registration,
                version,
            },
            runner,
        ))
    }

    async fn write(
        &self,
        link: &SlotLink,
        writer: &SlotWriter<'_>,
        act: WriteAct,
    ) -> Result<WriteOutcome, SlotError> {
        let (binding, _, runner) = self.linked().ok_or(SlotError::Revoked)?;
        let request = ProviderWrite {
            binding: binding.clone(),
            scope: link.scope.clone(),
            handle: link.handle.clone(),
            version: link.version.clone(),
            intent: Uuid::new_v4().to_string(),
            act,
        };
        let ended = Mutex::new(None);
        let decide = || -> BoxFuture<'_, WriteDecision> {
            let binding = binding.clone();
            let ended = &ended;
            Box::pin(async move {
                let refusal = if !(writer.shown)() {
                    Some(PAGE_CLOSED)
                } else {
                    match self
                        .admission(
                            &binding,
                            nessa_contract_work::methods::names::ISSUES_CALL_SLOT,
                        )
                        .await
                    {
                        Err(code) => Some(code),
                        Ok(_) if !(writer.shown)() => Some(PAGE_CLOSED),
                        Ok(_) => None,
                    }
                };
                *ended.lock().unwrap_or_else(PoisonError::into_inner) = refusal;
                let registration = Uuid::parse_str(&binding.registration).unwrap_or_default();
                let purpose = Purpose::Board(
                    binding.version,
                    registration,
                    nessa_contract_work::methods::names::ISSUES_CALL_SLOT,
                );
                match refusal {
                    None => WriteDecision {
                        permitted: true,
                        policies: admitted_actions(purpose)
                            .into_iter()
                            .map(str::to_owned)
                            .collect(),
                    },
                    Some(code) => WriteDecision {
                        permitted: false,
                        policies: vec![format!("refused:{code}")],
                    },
                }
            })
        };
        let outcome = match runner {
            Runner::Probe(probe) => {
                probe
                    .write(
                        self.session,
                        self.state.clock.as_ref(),
                        self.admitted(
                            &binding,
                            nessa_contract_work::methods::names::ISSUES_CALL_SLOT,
                        ),
                        async {
                            admit_now(
                                self.state,
                                self.session,
                                nessa_contract_work::methods::names::ISSUE_PROVIDERS_CHECK,
                            )
                            .await
                            .ok()
                        },
                        request,
                        &decide,
                    )
                    .await
            }
            Runner::Github(github) => {
                let writer = self.session.context().principal_id().as_str().to_owned();
                github.write(writer, request, &decide).await
            }
        };
        let refusal = *ended.lock().unwrap_or_else(PoisonError::into_inner);
        match (&outcome, refusal) {
            (WriteOutcome::Denied, Some(PAGE_CLOSED | SOURCE_STALE)) => Err(SlotError::Closed),
            _ => Ok(outcome),
        }
    }
}

const PAGE_CLOSED: &str = "issue_slot_closed";
const SOURCE_STALE: &str = "revision_moved";

fn refusal(code: &str) -> SlotError {
    match code {
        "not_allowed" | "not_signed_in" => SlotError::Denied,
        SOURCE_STALE | PAGE_CLOSED => SlotError::Closed,
        _ => SlotError::Unavailable,
    }
}

fn refused(outcome: WriteOutcome) -> SlotError {
    match outcome {
        WriteOutcome::Denied | WriteOutcome::Refused(WriteRefusal::Unsupported) => {
            SlotError::Denied
        }
        WriteOutcome::Refused(
            WriteRefusal::Revoked
            | WriteRefusal::Gone
            | WriteRefusal::NotShared
            | WriteRefusal::LocalOnly,
        ) => SlotError::Revoked,
        WriteOutcome::Refused(WriteRefusal::Conflict) => SlotError::Stale,
        WriteOutcome::Refused(WriteRefusal::Invalid) => SlotError::Invalid,
        WriteOutcome::Busy
        | WriteOutcome::Refused(WriteRefusal::RateLimited | WriteRefusal::Unavailable)
        | WriteOutcome::Applied { .. }
        | WriteOutcome::Unknown => SlotError::Unavailable,
    }
}

impl ProviderSlots for McpSlots<'_> {
    fn link<'a>(
        &'a self,
        owner: &'a Owner,
        project: &'a ProjectId,
        issue: &'a IssueId,
        source_version: u64,
    ) -> SlotFuture<'a, Result<Option<SlotLink>, SlotError>> {
        Box::pin(async move {
            self.hold(None);
            let Some((binding, runner)) = self.binding(owner, project, source_version).await else {
                return Ok(None);
            };
            let journal = match runner {
                Runner::Probe(probe) => probe
                    .mcp
                    .as_ref()
                    .ok_or(SlotError::Unavailable)?
                    .journal
                    .clone(),
                Runner::Github(github) => github.journal(),
            };
            let row = journal
                .mirror_link(binding.clone(), issue.clone())
                .await
                .map_err(|_| SlotError::Store)?;
            let Some(row) = row.filter(|row| row.shared) else {
                return Ok(None);
            };
            self.admission(
                &binding,
                nessa_contract_work::methods::names::ISSUES_OPEN_SLOT,
            )
            .await
            .map_err(refusal)?;
            let job = SlotJob::Offers {
                scope: row.scope.clone(),
                answer: None,
            };
            let SlotJob::Offers { answer, .. } = self.read(runner, &binding, job).await? else {
                return Err(SlotError::Unavailable);
            };
            let offered = answer.unwrap_or(Err(SlotError::Unavailable))?;
            let link = SlotLink {
                registration: binding.registration.clone(),
                grant: format!("{}/{}", binding.registration, row.scope),
                scope: row.scope,
                handle: row.handle,
                version: row.version,
            };
            self.hold(Some((binding, offered, runner)));
            Ok(Some(link))
        })
    }

    fn offers<'a>(
        &'a self,
        _link: &'a SlotLink,
        slot: SlotName,
    ) -> SlotFuture<'a, Result<bool, SlotError>> {
        let offered = self
            .linked()
            .is_some_and(|(_, offered, _)| offered.uri(slot).is_some());
        Box::pin(async move { Ok(offered) })
    }

    fn page<'a>(
        &'a self,
        link: &'a SlotLink,
        slot: SlotName,
    ) -> SlotFuture<'a, Result<Option<SlotPage>, SlotError>> {
        Box::pin(async move {
            let Some((binding, _, runner)) = self.linked() else {
                return Ok(None);
            };
            let key = SlotKey {
                scope: link.scope.clone(),
                handle: link.handle.clone(),
                version: link.version.clone(),
            };
            let job = SlotJob::Page(Box::new(PageJob {
                key,
                slot,
                answer: None,
            }));
            match self.read(runner, &binding, job).await? {
                SlotJob::Page(job) => job.answer.unwrap_or(Err(SlotError::Unavailable)),
                SlotJob::Offers { .. } => Err(SlotError::Unavailable),
            }
        })
    }

    fn comment<'a>(
        &'a self,
        link: &'a SlotLink,
        writer: &'a SlotWriter<'a>,
        body: String,
    ) -> SlotFuture<'a, Result<CommentOutcome, SlotError>> {
        Box::pin(async move {
            match self.write(link, writer, WriteAct::Comment { body }).await? {
                WriteOutcome::Applied {
                    comment: Some(comment),
                } => Ok(CommentOutcome::Applied { comment }),
                WriteOutcome::Applied { comment: None } | WriteOutcome::Unknown => {
                    Ok(CommentOutcome::Unknown)
                }
                outcome => Err(refused(outcome)),
            }
        })
    }

    fn react<'a>(
        &'a self,
        link: &'a SlotLink,
        writer: &'a SlotWriter<'a>,
        target: ReactionTarget,
        reaction: String,
        on: bool,
    ) -> SlotFuture<'a, Result<ReactOutcome, SlotError>> {
        Box::pin(async move {
            let target = match target {
                ReactionTarget::Issue => None,
                ReactionTarget::Comment(comment) => Some(comment),
            };
            let act = WriteAct::React {
                target,
                reaction,
                on,
            };
            match self.write(link, writer, act).await? {
                WriteOutcome::Applied { .. } => Ok(ReactOutcome::Applied),
                WriteOutcome::Unknown => Ok(ReactOutcome::Unknown),
                outcome => Err(refused(outcome)),
            }
        })
    }
}
