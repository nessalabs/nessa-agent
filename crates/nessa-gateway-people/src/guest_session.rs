use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth::adapters::guest_roster::GuestRoster;
use nessa_auth::application::org_link::OrgLinks;
use nessa_auth::application::ports::Clock;
use nessa_auth::{
    application::session::EnterGuestSession, application::session::GuestEntry,
    application::session::GuestRefusal, application::session::SessionJournal,
    application::session::SessionKind,
};
use nessa_auth::{
    domain::org_statement::StatementRefusal, domain::org_statement::VerifiedStatement,
};
use nessa_auth::{domain::AudienceId, domain::CredentialId, domain::OrganizationId};
use nessa_auth_pairing::adapters::org_statement::open;
use nessa_auth_pairing::domain::pairing::DeviceKey;
use nessa_contract_people::methods::GuestsRefresh;
use nessa_contract_people::methods::GuestsRefreshError;
use nessa_contract_people::shapes::{GuestsRefreshParams, GuestsRefreshResult};
use nessa_enterprise::link::application::LinkedOrganization;
use nessa_enterprise::link::visitor::{sharing_out_now, VisitorAdmitError, VisitorRoster};
use nessa_gateway_frame::{Caller, Handle, Refused, Routes};
use nessa_product_values::SharedRefusal;

use crate::statement_code::statement_code;

pub struct GuestSessions {
    pub roster: Arc<GuestRoster>,
    pub this_gateway: DeviceKey,
    pub organization: OrganizationId,
    pub audience: AudienceId,
    pub links: Arc<dyn OrgLinks>,
    pub journal: Arc<dyn SessionJournal>,
    pub clock: Arc<dyn Clock>,
}

pub struct VisitorSessions {
    pub roster: Arc<VisitorRoster>,
    pub linked: Arc<LinkedOrganization>,
}

pub struct GuestSessionArea {
    pub sessions: Option<Arc<GuestSessions>>,
    pub visitors: Option<VisitorSessions>,
}

impl GuestSessionArea {
    pub fn routes(self) -> Routes {
        Routes::new().on::<GuestsRefresh, _>(&Arc::new(self))
    }
}

#[async_trait]
impl Handle<GuestsRefresh> for GuestSessionArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: GuestsRefreshParams,
    ) -> Result<GuestsRefreshResult, Refused<GuestsRefreshError>> {
        let unavailable = Refused::Shared(SharedRefusal::Unavailable);
        let opened = || open(&params.statement).map_err(because);
        let until_ms = match caller.session().kind() {
            SessionKind::Guest => {
                let sessions = self.sessions.clone().ok_or(unavailable)?;
                sessions.refresh(caller.credential(), opened()?).await
            }
            SessionKind::Visitor => {
                let visitors = self.visitors.as_ref().ok_or(unavailable)?;
                visitors.refresh(caller.credential(), &opened()?).await
            }
            _ => Err(Refused::Because(GuestsRefreshError::NotAGuest)),
        };
        Ok(GuestsRefreshResult {
            until_ms: until_ms?,
        })
    }
}

impl VisitorSessions {
    async fn refresh(
        &self,
        credential: &CredentialId,
        statement: &VerifiedStatement,
    ) -> Result<u64, Refused<GuestsRefreshError>> {
        let slot = self.roster.slot_of(credential).await;
        let slot = slot.ok_or(Refused::Because(GuestsRefreshError::GuestEnded))?;
        let sharing_out = sharing_out_now(&self.linked).await;
        let next = self
            .roster
            .refresh(&slot, statement, &slot.window_key, sharing_out)
            .await;
        next.map(|next| next.claim.until_ms)
            .map_err(|refused| match refused {
                VisitorAdmitError::Statement(refusal) => because(refusal),
                VisitorAdmitError::Refused(ref rule) if !refused.is_momentary() => refused_by(rule),
                _ => Refused::Shared(SharedRefusal::Unavailable),
            })
    }
}

impl GuestSessions {
    async fn refresh(
        self: Arc<Self>,
        credential: &CredentialId,
        statement: VerifiedStatement,
    ) -> Result<u64, Refused<GuestsRefreshError>> {
        let (roster, credential) = (self.roster.clone(), credential.clone());
        let refreshed = roster.transact(move |transition| async move {
            let ended = || Refused::Because(GuestsRefreshError::GuestEnded);
            let held = self.roster.current_by_credential(&credential);
            let held = held.ok_or_else(ended)?;
            let enter = EnterGuestSession {
                links: self.links.as_ref(),
                clock: self.clock.as_ref(),
                this_gateway: &self.this_gateway,
                organization: &self.organization,
                audience: &self.audience,
                journal: self.journal.as_ref(),
                held: self.roster.as_ref(),
            };
            let next = enter.execute(&statement, held.guest_key(), GuestEntry::Refresh(&held));
            let next = next.await.map_err(|refusal| match refusal {
                GuestRefusal::Statement(refusal) => because(refusal),
                GuestRefusal::NotLinked => ended(),
                GuestRefusal::Unavailable => Refused::Shared(SharedRefusal::Unavailable),
            })?;
            let until_ms = next.until_ms();
            let roster = &self.roster;
            if !roster.refresh_by_credential(&transition, &credential, next) {
                return Err(ended());
            }
            Ok(until_ms)
        });
        refreshed.await
    }
}

fn refused_by(rule: &str) -> Refused<GuestsRefreshError> {
    Refused::Because(match rule {
        "older_statement" | "not_newer_in_window" => GuestsRefreshError::StatementOlder,
        "not_toward_here" => GuestsRefreshError::StatementOtherGateway,
        _ => GuestsRefreshError::GuestEnded,
    })
}

fn because(refusal: StatementRefusal) -> Refused<GuestsRefreshError> {
    Refused::Because(statement_code!(GuestsRefreshError, refusal, StatementOlder))
}
