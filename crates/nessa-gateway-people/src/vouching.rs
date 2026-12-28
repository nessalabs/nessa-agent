use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth::application::org_publication::OrganizationSnapshot;
use nessa_auth::application::ports::Clock;
use nessa_auth::{
    application::session::SessionEvent, application::session::SessionJournal,
    application::session::SessionKind, application::session::SessionRecord,
    application::session::VisitorRecordFacts,
};
use nessa_auth::{
    domain::org_statement::OrgStatement, domain::org_statement::StatementBody,
    domain::org_statement::MAX_SESSION_LIFE_MS,
};
use nessa_auth::{domain::GroupId, domain::OrganizationId, domain::PrincipalId};
use nessa_auth_pairing::domain::pairing::DeviceKey;
use nessa_contract_people::methods::{
    VisitorsAttest, VisitorsAttestError, VisitorsListOffers, VisitorsListOffersError,
};
use nessa_contract_people::shapes::{
    DirectoryOrganization, ShareSubjectRef, VisitorOffer, VisitorsAttestParams,
    VisitorsAttestResult, VisitorsListOffersResult,
};
use nessa_enterprise::application::{VisitorDecision, VisitorPolicyEvaluator};
use nessa_enterprise::domain::{
    fresh, offers_to, vouch_facts, EnterpriseView, PersonId, ShareSubject, Sharing,
    VisitorVouchFacts, VouchFacts,
};
use nessa_enterprise::link::application::LinkedOrganization;
use nessa_gateway_frame::{fit, Caller, Handle, Refused, Routes};
use nessa_product_values::{ErrorCode, Method, NoParams, SharedRefusal};
use nessa_protocol::protocol::LISTED_ROOM_BYTES;

use crate::attest::OrgSeal;

const MOST_OFFERS: usize = 256;

pub struct Voucher {
    pub linked: Arc<LinkedOrganization>,
    pub policy: Arc<dyn VisitorPolicyEvaluator>,
    pub seal: Arc<dyn OrgSeal>,
    pub journal: Arc<dyn SessionJournal>,
}

pub struct VouchingArea {
    pub voucher: Option<Voucher>,
    pub clock: Arc<dyn Clock>,
}

impl VouchingArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<VisitorsAttest, _>(&area)
            .on::<VisitorsListOffers, _>(&area)
    }
}

struct Visit {
    toward: OrganizationId,
    window_key: DeviceKey,
}

struct Known {
    view: Option<EnterpriseView>,
    registry: OrganizationSnapshot,
    person: Option<PersonId>,
    now_ms: u64,
}

#[async_trait]
impl Handle<VisitorsAttest> for VouchingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: VisitorsAttestParams,
    ) -> Result<VisitorsAttestResult, Refused<VisitorsAttestError>> {
        let malformed = Refused::Shared(SharedRefusal::InvalidRequest);
        let toward = OrganizationId::new(params.toward).ok();
        let key = DeviceKey::from_hex(&params.window_key);
        let (toward, window_key) = toward.zip(key).ok_or(malformed)?;
        let visit = Visit { toward, window_key };
        let voucher = self.voucher.as_ref().ok_or(unavailable())?;
        let known = self.known(voucher, caller).await.ok_or(unavailable())?;
        let facts = known.facts(caller, &visit.toward);
        if let VisitorDecision::Deny(rule) = voucher.policy.evaluate_vouch(&facts) {
            return Err(voucher.refuse(caller, &visit, &known, &rule).await);
        }
        voucher.vouch(caller, visit, known).await
    }
}

#[async_trait]
impl Handle<VisitorsListOffers> for VouchingArea {
    async fn handle(
        &self,
        caller: &Caller,
        _: NoParams,
    ) -> Result<VisitorsListOffersResult, Refused<VisitorsListOffersError>> {
        let unavailable = || Refused::Shared(SharedRefusal::Unavailable);
        let Some(voucher) = &self.voucher else {
            return Ok(VisitorsListOffersResult {
                items: Vec::new(),
                server_now_ms: self.clock.unix_milliseconds(),
                complete: true,
            });
        };
        voucher.linked.link.catch_up().await;
        let known = self.known(voucher, caller).await.ok_or(unavailable())?;
        let view = known.view.as_ref();
        let view = view
            .filter(|view| fresh(view, known.now_ms))
            .ok_or(Refused::Because(VisitorsListOffersError::ViewTooOld))?;
        let offers = known.person.as_ref().map_or_else(Vec::new, |person| {
            offers_to(view, person, &known.groups(caller, person))
        });
        let mut items = Vec::new();
        for (entry, offer) in offers {
            let facts = known.facts(caller, &entry.organization);
            if let VisitorDecision::Deny(rule) = voucher.policy.evaluate_vouch(&facts) {
                match listing_nothing(&rule) {
                    Some(code) => return Err(Refused::Because(code)),
                    None => continue,
                }
            }
            items.push(VisitorOffer {
                organization: DirectoryOrganization {
                    organization: entry.organization.as_str().to_owned(),
                    name: entry.name.as_str().to_owned(),
                },
                subject: subject(&offer.subject, view.organization()),
                offer_revision: offer.offer_revision,
            });
        }
        let (items, complete) = fit(items, MOST_OFFERS, LISTED_ROOM_BYTES);
        Ok(VisitorsListOffersResult {
            items,
            server_now_ms: known.now_ms,
            complete,
        })
    }
}

fn subject(offered: &ShareSubject, home: &OrganizationId) -> ShareSubjectRef {
    let (kind, id) = match offered {
        ShareSubject::Person(person) => ("person", person.as_str()),
        ShareSubject::Team { group, .. } => ("group", group.as_str()),
    };
    ShareSubjectRef {
        kind: kind.to_owned(),
        id: id.to_owned(),
        organization_id: Some(home.as_str().to_owned()),
    }
}

impl VouchingArea {
    async fn known(&self, voucher: &Voucher, caller: &Caller) -> Option<Known> {
        let linked = &voucher.linked;
        let person = linked.local_person(caller.principal()).await;
        let registry = linked.registry.snapshot(linked.link.organization()).await;
        Some(Known {
            registry: registry.ok()?,
            view: linked.link.cache().held(),
            person,
            now_ms: self.clock.unix_milliseconds(),
        })
    }
}

impl Known {
    fn facts(&self, caller: &Caller, toward: &OrganizationId) -> VisitorVouchFacts {
        let vouch = self.view.as_ref().map(|view| match &self.person {
            Some(person) => vouch_facts(view, person, toward, self.now_ms),
            None => VouchFacts {
                target_joined: toward != view.organization() && view.is_joined(toward),
                active_member_here: false,
                view_fresh: fresh(view, self.now_ms),
            },
        });
        VisitorVouchFacts {
            is_person_session: caller.session().kind() == SessionKind::Person,
            has_grant: true,
            view_fresh: vouch.is_some_and(|vouch| vouch.view_fresh),
            target_joined: vouch.is_some_and(|vouch| vouch.target_joined),
            active_member_here: vouch.is_some_and(|vouch| vouch.active_member_here),
            sharing_in_on: self.sharing_in(),
            target_has_origin: self.origin(toward).is_some(),
        }
    }

    fn sharing_in(&self) -> bool {
        let Some(view) = &self.view else {
            return false;
        };
        let rule = self.registry.rule.as_ref();
        rule.map_or(view.policy().sharing_in == Sharing::On, |rule| {
            rule.sharing_in
        })
    }

    fn origin(&self, organization: &OrganizationId) -> Option<String> {
        let entry = self.view.as_ref()?.org(organization)?;
        Some(entry.origin.as_ref()?.as_str().to_owned())
    }

    fn groups(&self, caller: &Caller, person: &PersonId) -> Vec<GroupId> {
        let teams = self.registry.teams.iter();
        let theirs = teams.filter(|team| {
            let mut members = team.members.iter();
            members.any(|m| m.as_str() == person.as_str() || m == caller.principal())
        });
        theirs.map(|team| team.group.clone()).collect()
    }

    fn record(
        &self,
        caller: &Caller,
        visit: &Visit,
        signer: &OrganizationId,
        outcome: Outcome,
    ) -> SessionRecord {
        let known = self.person.as_ref();
        let person = known.and_then(|person| PrincipalId::new(person.as_str()).ok());
        let view = self.view.as_ref();
        let credential = caller.credential();
        let (event, rule, until_ms) = match outcome {
            Outcome::Vouched { until_ms } => (SessionEvent::Vouched, None, until_ms),
            Outcome::Refused(rule) => (SessionEvent::VouchRefused(rule), Some(rule), 0),
        };
        SessionRecord {
            event,
            kind: caller.session().kind(),
            session: credential.as_str().to_owned(),
            credential: Some(credential.clone()),
            principal: Some(caller.principal().clone()),
            organization: Some(signer.clone()),
            initiator: Some(caller.principal().clone()),
            method: Some(VisitorsAttest::NAME.to_owned()),
            target: None,
            asked_by: None,
            guest: None,
            visitor: Some(VisitorRecordFacts {
                signer: signer.clone(),
                person: person.unwrap_or_else(|| caller.principal().clone()),
                window_key: visit.window_key,
                enterprise: view
                    .map_or_else(String::new, |view| view.enterprise().as_str().to_owned()),
                statement_view_revision: view.map_or(0, |view| view.revision().get()),
                registry_revision: self.registry.revision,
                b_view_revision: 0,
                subject: format!("org:{}", visit.toward.as_str()),
                dialed_revision: 0,
                rule,
                until_ms,
            }),
            bridge: None,
            app: None,
        }
    }
}

enum Outcome {
    Vouched { until_ms: u64 },
    Refused(&'static str),
}

impl Voucher {
    async fn refuse(
        &self,
        caller: &Caller,
        visit: &Visit,
        known: &Known,
        rule: &str,
    ) -> Refused<VisitorsAttestError> {
        let code = refusing(rule);
        let told = code.as_ref().map_or("denied", ErrorCode::code);
        let signer = self.linked.link.organization();
        let record = known.record(caller, visit, signer, Outcome::Refused(told));
        if self.journal.record(record).await.is_err() {
            tracing::error!(rule = told, "a refused vouch was not written down");
        }
        code.map_or(Refused::Shared(SharedRefusal::NotAllowed), Refused::Because)
    }

    async fn vouch(
        &self,
        caller: &Caller,
        visit: Visit,
        known: Known,
    ) -> Result<VisitorsAttestResult, Refused<VisitorsAttestError>> {
        let signer = self.linked.link.organization();
        let view = known.view.as_ref().ok_or(unavailable())?;
        let person = known.person.as_ref().ok_or(unavailable())?;
        let origin = known.origin(&visit.toward).ok_or(unavailable())?;
        let until_ms = known.now_ms.saturating_add(MAX_SESSION_LIFE_MS);
        let statement = OrgStatement::new(
            signer.clone(),
            self.seal.key(),
            known.now_ms,
            until_ms,
            StatementBody::VisitorSession {
                person: PrincipalId::new(person.as_str()).map_err(|_| unavailable())?,
                window_key: visit.window_key,
                toward: visit.toward.clone(),
                enterprise: view.enterprise().as_str().to_owned(),
                view_revision: view.revision().get(),
                registry_revision: known.registry.revision,
                groups: known.groups(caller, person),
            },
        );
        let statement = statement.map_err(|_| unavailable())?;
        let sealed = self.seal.seal(&statement).ok_or(unavailable())?;
        let record = known.record(caller, &visit, signer, Outcome::Vouched { until_ms });
        let written = self.journal.record(record).await;
        written.map_err(|_| unavailable())?;
        Ok(VisitorsAttestResult {
            statement: sealed,
            until_ms,
            origin,
            server_now_ms: known.now_ms,
        })
    }
}

fn listing_nothing(rule: &str) -> Option<VisitorsListOffersError> {
    use VisitorsListOffersError as Code;
    Some(match rule {
        "not_person_session" => Code::NotAPerson,
        "view_too_old" => Code::ViewTooOld,
        "sharing_in_off" => Code::SharingInOff,
        _ => return None,
    })
}

fn refusing(rule: &str) -> Option<VisitorsAttestError> {
    use VisitorsAttestError as Code;
    Some(match rule {
        "not_person_session" => Code::NotAPerson,
        "view_too_old" => Code::ViewTooOld,
        "target_not_joined" => Code::TargetNotJoined,
        "not_active_member" => Code::NotActiveMember,
        "sharing_in_off" => Code::SharingInOff,
        "target_has_no_origin" => Code::TargetHasNoOrigin,
        _ => return None,
    })
}

fn unavailable() -> Refused<VisitorsAttestError> {
    Refused::Shared(SharedRefusal::Unavailable)
}
