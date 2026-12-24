use std::sync::Arc;

use nessa_auth::application::owner_moves::OwnersSteady;
use nessa_auth::application::ports::AccessHold;
use nessa_contract_work::shapes::{
    IssueErrorCode as Code, IssueSlotCallParams, IssueSlotCallResult, IssueSlotName,
    IssueSlotResult, IssueSyncParams, IssueSyncStatus, ProviderCloseOutcome, ProviderCloseParams,
    ProviderProbeParams,
};
use nessa_gateway_frame::Caller;
use nessa_issues::application::SourceView;
use nessa_issues::domain::{Issue, ProjectId};
use nessa_issues_wire::{ProbeRefused, TrackerCode, TrackerRefused};
use nessa_product_values::SharedRefusal;
use uuid::Uuid;

use super::issue_access::{IssueAccess, IssueBoard};
use super::issue_slots::Pages;
use super::provider_board::NotDone;
use super::provider_connection::ProviderConnection;
use super::provider_probe::{self, Purpose};
use super::state::ProductRouteState;

pub struct TrackerAccess {
    state: ProductRouteState,
    issues: IssueAccess,
}

pub struct SelectedTracker {
    pub project: ProjectId,
    pub registration: Uuid,
    pub access: AccessHold,
    pub steady: OwnersSteady,
}

fn source_code(code: &str) -> Code {
    match code {
        "issue_source_stale" => Code::IssueSourceStale,
        "forbidden" | "unauthorized" => Code::IssueNotPermitted,
        "invalid_request" => Code::InvalidRequest,
        _ => Code::IssuesUnavailable,
    }
}

fn shared(code: &str) -> SharedRefusal {
    SharedRefusal::from_code(code).unwrap_or(SharedRefusal::Unavailable)
}

fn not_done(refusal: NotDone, code: impl Into<TrackerCode>) -> TrackerRefused {
    TrackerRefused {
        code: code.into(),
        may_have_happened: refusal.may_have_happened,
    }
}

fn close_code(code: &str) -> TrackerCode {
    match code {
        "issues_unavailable" => Code::IssuesUnavailable.into(),
        "issue_source_stale" => Code::IssueSourceStale.into(),
        code => shared(code).into(),
    }
}

impl TrackerAccess {
    pub fn over(state: ProductRouteState) -> Self {
        Self {
            issues: IssueAccess::over(state.clone()),
            state,
        }
    }

    fn on(&self, caller: &Caller) -> ProductRouteState {
        self.state.on(caller)
    }

    fn connection(&self, caller: &Caller) -> Option<Arc<ProviderConnection>> {
        self.state.provider_connections.find(caller.connection())
    }

    pub async fn on_offer(
        &self,
        caller: &Caller,
        project: &ProjectId,
        view: &SourceView,
    ) -> Option<String> {
        let (state, session) = (self.on(caller), caller.session());
        provider_probe::available(&state, session, caller.frame(), project, view)
            .await
            .unwrap_or_default()
    }

    pub async fn select(
        &self,
        caller: &Caller,
        project: &str,
        provider: &str,
        version: u64,
    ) -> Result<SelectedTracker, TrackerRefused> {
        let not_theirs = || TrackerRefused::before(Code::IssueNotPermitted);
        let session = caller.session();
        let probe = self.state.probe_for(session).ok_or_else(not_theirs)?;
        let binding = probe
            .binding
            .as_ref()
            .filter(|bound| bound.provider_id == provider && bound.project.as_str() == project)
            .ok_or_else(not_theirs)?;
        let (access, steady) = provider_probe::check(
            &self.on(caller),
            session,
            caller.frame(),
            probe.clone(),
            Some(version),
        )
        .await
        .map_err(|refusal| TrackerRefused::before(source_code(refusal.code)))?
        .ok_or_else(|| TrackerRefused::before(Code::IssuesUnavailable))?;
        Ok(SelectedTracker {
            project: binding.project.clone(),
            registration: binding.registration,
            access,
            steady,
        })
    }

    pub async fn release(
        &self,
        caller: &Caller,
        project: &ProjectId,
        version: u64,
    ) -> Result<(AccessHold, OwnersSteady), TrackerRefused> {
        provider_probe::guarded(
            &self.on(caller),
            caller.session(),
            caller.frame(),
            project,
            Purpose::Release(version),
            None,
        )
        .await
        .map_err(|code| TrackerRefused::before(source_code(code)))
    }

    pub async fn sync(
        &self,
        caller: &Caller,
        params: &IssueSyncParams,
    ) -> Result<IssueSyncStatus, TrackerRefused> {
        super::provider_board::sync(&self.on(caller), caller.session(), caller.frame(), params)
            .await
            .map_err(|refusal| {
                let code = source_code(refusal.code);
                not_done(refusal, code)
            })
    }

    fn pages<'a>(
        &'a self,
        method: &'static str,
        caller: &'a Caller,
        board: &IssueBoard,
    ) -> Result<Pages<'a>, TrackerRefused> {
        let asking = self.issues.asking(method, caller, board);
        let transfers = &self.state.accounts.held_transfers;
        Ok(Pages {
            asking: asking.map_err(TrackerRefused::before)?,
            connection: self.connection(caller),
            transfers: transfers.find(caller.connection()),
        })
    }

    pub async fn open_page(
        &self,
        method: &'static str,
        caller: &Caller,
        board: &IssueBoard,
        issue: &Issue,
        slot: IssueSlotName,
    ) -> Result<IssueSlotResult, TrackerRefused> {
        let here = Self::over(self.on(caller));
        let pages = here.pages(method, caller, board)?;
        pages.open(issue, slot).await
    }

    pub async fn call_page(
        &self,
        method: &'static str,
        caller: &Caller,
        board: &IssueBoard,
        params: IssueSlotCallParams,
    ) -> Result<IssueSlotCallResult, TrackerRefused> {
        let here = Self::over(self.on(caller));
        let pages = here.pages(method, caller, board)?;
        pages.call(params).await
    }

    pub fn end_page(&self, caller: &Caller, page: &str) {
        if let Some(connection) = self.connection(caller) {
            connection.pages(|pages| pages.close(page));
        }
    }

    pub async fn probe(
        &self,
        caller: &Caller,
        params: ProviderProbeParams,
    ) -> Result<(), ProbeRefused> {
        let session = caller.session();
        let unavailable = ProbeRefused::NotAsked(SharedRefusal::Unavailable);
        let probe = self.state.probe_for(session).cloned().ok_or(unavailable)?;
        match (&probe.binding, params.binding) {
            (None, None) => {}
            (Some(bound), Some(named))
                if bound.project.as_str() == named.project_id
                    && bound.provider_id == named.provider_id => {}
            _ => return Err(unavailable),
        }
        provider_probe::check(&self.on(caller), session, caller.frame(), probe, None)
            .await
            .map(drop)
            .map_err(|refusal| match refusal.code {
                "audit_unavailable" => ProbeRefused::NotRecorded {
                    asked: refusal.may_have_happened,
                },
                code if refusal.may_have_happened => ProbeRefused::Asked(shared(code)),
                code => ProbeRefused::NotAsked(shared(code)),
            })
    }

    pub async fn close_issue(
        &self,
        caller: &Caller,
        params: ProviderCloseParams,
    ) -> Result<ProviderCloseOutcome, TrackerRefused> {
        let not_allowed = || TrackerRefused::before(SharedRefusal::NotAllowed);
        let (state, session) = (self.on(caller), caller.session());
        let snapshot = provider_probe::standing(&state, session)
            .await
            .ok_or_else(not_allowed)?;
        let revision = snapshot.revision;
        let closing = self
            .connection(caller)
            .ok_or_else(not_allowed)?
            .closes_under(caller.frame(), snapshot)
            .ok_or_else(|| TrackerRefused::before(SharedRefusal::Busy))?;
        let outcome = super::provider_board::close(
            &state,
            session,
            caller.frame(),
            &params,
            closing.connection(),
            revision,
        )
        .await
        .map_err(|refusal| {
            let code = close_code(refusal.code);
            not_done(refusal, code)
        })?;
        closing.answered();
        Ok(outcome)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_product_values::ErrorCode;

    #[test]
    fn a_code_no_provider_path_gives_is_only_unavailable() {
        assert_eq!(shared("else").code(), "temporarily_unavailable");
        assert_eq!(close_code("else"), SharedRefusal::Unavailable.into());
        assert_eq!(source_code("else"), Code::IssuesUnavailable);
    }
}
