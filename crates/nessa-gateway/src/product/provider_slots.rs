use super::issues::requested_owner;
use super::provider_probe::{admitted_actions, project_admission, Purpose};
use super::socket::admit_now;
use super::state::ProductRouteState;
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
use nessa_issues::application::{MirrorBinding, WriteAct};
use nessa_issues::domain::{IssueId, ProjectId};
use nessa_protocol::product::generated::product_method;
use std::sync::{Mutex, PoisonError};
use uuid::Uuid;

pub(super) struct McpSlots<'c> {
    state: &'c ProductRouteState,
    session: &'c AuthenticatedSession,
    request: &'c str,
    probe: &'c Probe,
    registration: Uuid,
    linked: Mutex<Option<(MirrorBinding, Offered)>>,
}

impl<'c> McpSlots<'c> {
    pub(super) fn for_session(
        state: &'c ProductRouteState,
        session: &'c AuthenticatedSession,
        request: &'c str,
    ) -> Option<Self> {
        let probe = state.probe_for(session)?;
        probe.mcp.as_ref()?;
        let registration = probe
            .binding
            .as_ref()
            .filter(|bound| bound.durable)?
            .registration;
        Some(Self {
            state,
            session,
            request,
            probe,
            registration,
            linked: Mutex::new(None),
        })
    }

    fn linked(&self) -> Option<(MirrorBinding, Offered)> {
        self.linked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn hold(&self, linked: Option<(MirrorBinding, Offered)>) {
        *self.linked.lock().unwrap_or_else(PoisonError::into_inner) = linked;
    }

    async fn admission(
        &self,
        binding: &MirrorBinding,
        method: &'static str,
    ) -> Result<AuthenticatedSession, &'static str> {
        let purpose = Purpose::Board(binding.version, self.registration, method);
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

    async fn read(&self, binding: &MirrorBinding, job: SlotJob) -> Result<SlotJob, SlotError> {
        self.probe
            .slot_read(
                self.session,
                self.state.clock.as_ref(),
                self.admitted(binding, product_method::ISSUE_SLOT),
                async {
                    admit_now(self.state, self.session, product_method::PROVIDERS_PROBE)
                        .await
                        .ok()
                },
                job,
            )
            .await
            .ok_or(SlotError::Unavailable)
    }

    fn binding(&self, owner: &Owner, project: &ProjectId, version: u64) -> Option<MirrorBinding> {
        let bound = self.probe.binding.as_ref()?;
        let own = requested_owner(self.session, None)?;
        (&bound.project == project && &own == owner).then(|| MirrorBinding {
            owner: own,
            project: project.clone(),
            registration: self.registration.to_string(),
            version,
        })
    }

    async fn write(
        &self,
        link: &SlotLink,
        writer: &SlotWriter<'_>,
        act: WriteAct,
    ) -> Result<WriteOutcome, SlotError> {
        let (binding, _) = self.linked().ok_or(SlotError::Revoked)?;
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
                        .admission(&binding, product_method::ISSUE_SLOT_CALL)
                        .await
                    {
                        Err(code) => Some(code),
                        Ok(_) if !(writer.shown)() => Some(PAGE_CLOSED),
                        Ok(_) => None,
                    }
                };
                *ended.lock().unwrap_or_else(PoisonError::into_inner) = refusal;
                let purpose = Purpose::Board(
                    binding.version,
                    self.registration,
                    product_method::ISSUE_SLOT_CALL,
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
        let outcome = self
            .probe
            .write(
                self.session,
                self.state.clock.as_ref(),
                self.admitted(&binding, product_method::ISSUE_SLOT_CALL),
                async {
                    admit_now(self.state, self.session, product_method::PROVIDERS_PROBE)
                        .await
                        .ok()
                },
                request,
                &decide,
            )
            .await;
        let refusal = *ended.lock().unwrap_or_else(PoisonError::into_inner);
        match (&outcome, refusal) {
            (WriteOutcome::Denied, Some(PAGE_CLOSED | SOURCE_STALE)) => Err(SlotError::Closed),
            _ => Ok(outcome),
        }
    }
}

const PAGE_CLOSED: &str = "issue_slot_closed";
const SOURCE_STALE: &str = "issue_source_stale";

fn refusal(code: &str) -> SlotError {
    match code {
        "forbidden" | "unauthorized" => SlotError::Denied,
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
            let Some(binding) = self.binding(owner, project, source_version) else {
                return Ok(None);
            };
            let source = self.probe.mcp.as_ref().ok_or(SlotError::Unavailable)?;
            let row = source
                .journal
                .mirror_link(binding.clone(), issue.clone())
                .await
                .map_err(|_| SlotError::Store)?;
            let Some(row) = row.filter(|row| row.shared) else {
                return Ok(None);
            };
            self.admission(&binding, product_method::ISSUE_SLOT)
                .await
                .map_err(refusal)?;
            let job = SlotJob::Offers {
                scope: row.scope.clone(),
                answer: None,
            };
            let SlotJob::Offers { answer, .. } = self.read(&binding, job).await? else {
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
            self.hold(Some((binding, offered)));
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
            .is_some_and(|(_, offered)| offered.uri(slot).is_some());
        Box::pin(async move { Ok(offered) })
    }

    fn page<'a>(
        &'a self,
        link: &'a SlotLink,
        slot: SlotName,
    ) -> SlotFuture<'a, Result<Option<SlotPage>, SlotError>> {
        Box::pin(async move {
            let Some((binding, _)) = self.linked() else {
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
            match self.read(&binding, job).await? {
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
