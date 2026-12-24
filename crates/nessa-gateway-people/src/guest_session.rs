use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth::adapters::guest_roster::GuestRoster;
use nessa_auth::adapters::org_statement::open;
use nessa_auth::application::org_link::OrgLinks;
use nessa_auth::application::ports::Clock;
use nessa_auth::application::session::{
    EnterGuestSession, GuestEntry, GuestRefusal, SessionJournal, SessionKind,
};
use nessa_auth::domain::org_statement::{StatementRefusal, VerifiedStatement};
use nessa_auth::domain::pairing::DeviceKey;
use nessa_auth::domain::{AudienceId, CredentialId, OrganizationId};
use nessa_contract_people::methods::GuestsRefresh;
use nessa_contract_people::methods::GuestsRefreshError;
use nessa_contract_people::shapes::{GuestsRefreshParams, GuestsRefreshResult};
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

pub struct GuestSessionArea {
    pub sessions: Option<Arc<GuestSessions>>,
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
        if caller.session().kind() != SessionKind::Guest {
            return Err(Refused::Because(GuestsRefreshError::NotAGuest));
        }
        let unavailable = Refused::Shared(SharedRefusal::Unavailable);
        let sessions = self.sessions.clone().ok_or(unavailable)?;
        let statement = open(&params.statement).map_err(because)?;
        let until_ms = sessions.refresh(caller.credential(), statement).await;
        Ok(GuestsRefreshResult {
            until_ms: until_ms?,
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

fn because(refusal: StatementRefusal) -> Refused<GuestsRefreshError> {
    Refused::Because(statement_code!(GuestsRefreshError, refusal, StatementOlder))
}
