use nessa_auth::{
    application::org_offers::GatewayRegistration, application::org_offers::GuestAdmission,
    application::org_offers::GuestStatementSeal, application::org_offers::OfferPolicyEvaluator,
    application::org_offers::OfferRefusal, application::org_offers::OfferRequest,
    application::org_offers::OrgOffers, application::org_offers::Reaching,
    application::org_offers::SealedStatement, application::org_offers::ShareOffer,
    application::ports::Clock, domain::org_statement::OrgStatement,
    domain::org_statement::StatementBody, domain::org_statement::MAX_REGISTRATION_LIFE_MS,
    domain::org_statement::MAX_SESSION_LIFE_MS, domain::OrganizationId, domain::PrincipalId,
};
use nessa_auth_pairing::domain::pairing::DeviceKey;
use std::sync::Arc;

pub trait OrgSeal: Send + Sync {
    fn key(&self) -> DeviceKey;
    fn seal(&self, statement: &OrgStatement) -> Option<String>;
    fn proves_gateway(
        &self,
        gateway: &DeviceKey,
        organization: &OrganizationId,
        person: &PrincipalId,
        proved_at_ms: u64,
        proof: &[u8; 64],
    ) -> bool;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrgRefusal {
    Invalid,
    NotAMember,
    ProofInvalid,
    NoOffer,
    NotRegistered,
    SubjectNotFound,
    OfferNotFound,
    Capacity,
    Unavailable,
}

impl From<OfferRefusal> for OrgRefusal {
    fn from(refusal: OfferRefusal) -> Self {
        match refusal {
            OfferRefusal::Invalid => Self::Invalid,
            OfferRefusal::NotAMember => Self::NotAMember,
            OfferRefusal::NotRegistered => Self::NotRegistered,
            OfferRefusal::SubjectNotFound => Self::SubjectNotFound,
            OfferRefusal::NotFound => Self::OfferNotFound,
            OfferRefusal::NoOffer => Self::NoOffer,
            OfferRefusal::StaleProof => Self::ProofInvalid,
            OfferRefusal::Capacity => Self::Capacity,
            OfferRefusal::Unavailable => Self::Unavailable,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrgKeys {
    pub organization: OrganizationId,
    pub name: String,
    pub keys: Vec<DeviceKey>,
    pub relay: Option<String>,
}

pub type Sealed = SealedStatement;

struct SessionSeal<'a> {
    attest: &'a OrgAttest,
    organization: &'a OrganizationId,
    now_ms: u64,
    gateway_key: DeviceKey,
    guest_key: DeviceKey,
}

impl GuestStatementSeal for SessionSeal<'_> {
    fn seal(&self, reaching: &Reaching) -> Option<SealedStatement> {
        self.attest
            .sealed(
                self.organization,
                self.now_ms,
                MAX_SESSION_LIFE_MS,
                StatementBody::GuestSession {
                    person: reaching.person.clone(),
                    guest_key: self.guest_key,
                    gateway_key: self.gateway_key,
                    groups: reaching.groups.clone(),
                    registry_revision: reaching.revision,
                },
            )
            .ok()
    }
}

pub struct OrgAttest {
    seal: Arc<dyn OrgSeal>,
    offers: Arc<dyn OrgOffers>,
    policy: Arc<dyn OfferPolicyEvaluator>,
    clock: Arc<dyn Clock>,
    name: Option<String>,
    relay: Option<String>,
}

impl OrgAttest {
    pub fn new(
        seal: Arc<dyn OrgSeal>,
        offers: Arc<dyn OrgOffers>,
        policy: Arc<dyn OfferPolicyEvaluator>,
        clock: Arc<dyn Clock>,
        name: Option<String>,
        relay: Option<String>,
    ) -> Self {
        Self {
            seal,
            offers,
            policy,
            clock,
            name,
            relay,
        }
    }

    pub fn keys(&self, organization: &OrganizationId) -> OrgKeys {
        OrgKeys {
            organization: organization.clone(),
            name: self
                .name
                .clone()
                .unwrap_or_else(|| organization.as_str().to_owned()),
            keys: vec![self.seal.key()],
            relay: self.relay.clone(),
        }
    }

    fn sealed(
        &self,
        organization: &OrganizationId,
        now_ms: u64,
        life_ms: u64,
        body: StatementBody,
    ) -> Result<Sealed, OrgRefusal> {
        let until_ms = now_ms.saturating_add(life_ms);
        let statement = OrgStatement::new(
            organization.clone(),
            self.seal.key(),
            now_ms,
            until_ms,
            body,
        )
        .map_err(|_| OrgRefusal::Unavailable)?;
        let statement = self.seal.seal(&statement).ok_or(OrgRefusal::Unavailable)?;
        Ok(Sealed {
            statement,
            until_ms,
        })
    }

    pub async fn attest_gateway(
        &self,
        organization: &OrganizationId,
        caller: &PrincipalId,
        gateway_key: DeviceKey,
        proved_at_ms: u64,
        proof: &[u8; 64],
    ) -> Result<Sealed, OrgRefusal> {
        let person = self.offers.person(organization, caller).await?;
        if !self
            .seal
            .proves_gateway(&gateway_key, organization, &person, proved_at_ms, proof)
        {
            return Err(OrgRefusal::ProofInvalid);
        }
        let now_ms = self.clock.unix_milliseconds();
        let sealed = self.sealed(
            organization,
            now_ms,
            MAX_REGISTRATION_LIFE_MS,
            StatementBody::GatewayRegistration {
                gateway_key,
                owner: person.clone(),
            },
        )?;
        self.offers
            .register(
                organization,
                caller,
                GatewayRegistration {
                    gateway_key,
                    owner: person,
                    proved_at_ms,
                    issued_at_ms: now_ms,
                    until_ms: sealed.until_ms,
                },
                now_ms,
            )
            .await?;
        Ok(sealed)
    }

    pub async fn attest_session(
        &self,
        organization: &OrganizationId,
        caller: &PrincipalId,
        gateway_key: DeviceKey,
        guest_key: DeviceKey,
    ) -> Result<Sealed, OrgRefusal> {
        let now_ms = self.clock.unix_milliseconds();
        let seal = SessionSeal {
            attest: self,
            organization,
            now_ms,
            gateway_key,
            guest_key,
        };
        Ok(self
            .offers
            .admit_guest(
                organization,
                caller,
                GuestAdmission {
                    gateway_key,
                    guest_key,
                    until_ms: now_ms.saturating_add(MAX_SESSION_LIFE_MS),
                },
                now_ms,
                self.policy.as_ref(),
                &seal,
            )
            .await?)
    }

    pub async fn offer(
        &self,
        organization: &OrganizationId,
        caller: &PrincipalId,
        request: OfferRequest,
    ) -> Result<String, OrgRefusal> {
        let now_ms = self.clock.unix_milliseconds();
        Ok(self
            .offers
            .offer(organization, caller, request, now_ms, self.policy.as_ref())
            .await?)
    }

    pub async fn withdraw(
        &self,
        organization: &OrganizationId,
        caller: &PrincipalId,
        offer_id: &str,
    ) -> Result<(), OrgRefusal> {
        let now_ms = self.clock.unix_milliseconds();
        Ok(self
            .offers
            .withdraw(organization, caller, offer_id, now_ms, self.policy.as_ref())
            .await?)
    }

    pub async fn sent(
        &self,
        organization: &OrganizationId,
        caller: &PrincipalId,
    ) -> Result<Vec<ShareOffer>, OrgRefusal> {
        Ok(self
            .offers
            .sent(organization, caller, self.policy.as_ref())
            .await?)
    }

    pub async fn offers(
        &self,
        organization: &OrganizationId,
        caller: &PrincipalId,
    ) -> Result<Vec<ShareOffer>, OrgRefusal> {
        let now_ms = self.clock.unix_milliseconds();
        Ok(self
            .offers
            .reaching(organization, caller, now_ms, self.policy.as_ref())
            .await?
            .offers)
    }
}
