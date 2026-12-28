use crate::application::{
    AdminSessions, Call, Caller, CallerCheck, CallerRefused, CheckedFrame, EnterpriseStore,
    SessionRefused,
};
use crate::domain::{
    open_invite, CallerProof, Digest, EnterpriseId, EnterpriseRecord, Milliseconds, Nonce,
    Observed, OrgState, Refusal, Standing,
};
use crate::infrastructure::caller_proof::{admin_intent, claim};
use crate::infrastructure::wire::encode_bytes;
use async_trait::async_trait;
use nessa_auth::domain::OrganizationId;
use nessa_auth::{
    domain::org_statement::accept_enterprise_call, domain::org_statement::OrgTrust,
    domain::org_statement::StatementBody, domain::org_statement::CLOCK_SKEW_MS,
};
use nessa_auth_pairing::adapters::org_statement::open;
use nessa_auth_pairing::domain::pairing::DeviceKey;
use nessa_types::http_origin::HttpOrigin;
use std::collections::btree_map::Entry;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

pub struct ServedCallerCheck {
    audience: HttpOrigin,
    store: Arc<dyn EnterpriseStore>,
    sessions: Arc<dyn AdminSessions>,
    seen: Mutex<BTreeMap<(OrganizationId, Nonce), u64>>,
}

struct Holding {
    record: EnterpriseRecord,
    keys: Vec<DeviceKey>,
    spent: Option<Refusal>,
}

impl ServedCallerCheck {
    pub fn for_term(
        audience: HttpOrigin,
        store: Arc<dyn EnterpriseStore>,
        sessions: Arc<dyn AdminSessions>,
    ) -> Self {
        Self {
            audience,
            store,
            sessions,
            seen: Mutex::new(BTreeMap::new()),
        }
    }

    async fn record(&self, enterprise: &EnterpriseId) -> Result<EnterpriseRecord, CallerRefused> {
        self.store
            .read(enterprise)
            .await
            .map_err(|_| CallerRefused::Unavailable)?
            .ok_or(CallerRefused::Unauthenticated)
    }

    async fn holding(
        &self,
        organization: &OrganizationId,
        call: &Call,
        now_ms: u64,
    ) -> Result<Holding, CallerRefused> {
        let holder = self
            .store
            .holder_of(organization)
            .await
            .map_err(|_| CallerRefused::Unavailable)?;
        let holder = match (holder, call) {
            (None, Call::Join { acceptance }) if &acceptance.organization == organization => {
                let record = self.record(&acceptance.enterprise).await?;
                let invite = record.invite(&acceptance.invite);
                if invite.is_none() {
                    return Err(CallerRefused::Unauthenticated);
                }
                let spent = open_invite(invite, now_ms).err();
                return Ok(Holding {
                    record,
                    keys: acceptance.keys.keys().to_vec(),
                    spent,
                });
            }
            (Some(holder), Call::Join { acceptance })
                if &acceptance.organization != organization
                    || acceptance.current_enterprise != holder =>
            {
                return Err(CallerRefused::Unauthenticated);
            }
            (Some(holder), _) => holder,
            (None, _) => return Err(CallerRefused::Unauthenticated),
        };
        let record = self.record(&holder).await?;
        if matches!(call, Call::Join { .. }) && !record.is_of_one() {
            return Err(CallerRefused::Unauthenticated);
        }
        let row = record
            .org(organization)
            .filter(|row| matches!(row.state(), OrgState::Joined | OrgState::Leaving))
            .ok_or(CallerRefused::Unauthenticated)?;
        let keys = row.keys().keys().to_vec();
        Ok(Holding {
            record,
            keys,
            spent: None,
        })
    }

    fn first_use(
        &self,
        organization: &OrganizationId,
        nonce: Nonce,
        until_ms: u64,
        now_ms: u64,
    ) -> bool {
        let mut seen = self
            .seen
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        seen.retain(|_, drop_at| *drop_at > now_ms);
        match seen.entry((organization.clone(), nonce)) {
            Entry::Vacant(slot) => {
                slot.insert(until_ms.saturating_add(CLOCK_SKEW_MS));
                true
            }
            Entry::Occupied(_) => false,
        }
    }

    async fn admin(
        &self,
        record: &EnterpriseRecord,
        via: OrganizationId,
        session: &str,
        intent: &Digest,
        now_ms: u64,
    ) -> Result<Caller, CallerRefused> {
        let binding = self
            .sessions
            .verify(record.identity(), session, &encode_bytes(intent), now_ms)
            .await
            .map_err(|refused| match refused {
                SessionRefused::Invalid => CallerRefused::SessionInvalid,
                SessionRefused::Unavailable => CallerRefused::Unavailable,
            })?;
        let person = record
            .resolve(&binding)
            .filter(|person| person.standing() == Standing::Active)
            .map(|person| person.id().clone())
            .filter(|person| record.members_of(&via).contains(person))
            .ok_or(CallerRefused::SessionInvalid)?;
        Ok(Caller::Admin {
            person,
            via,
            enterprise: record.id().clone(),
        })
    }
}

#[async_trait]
impl CallerCheck for ServedCallerCheck {
    async fn check(
        &self,
        channel: &Digest,
        frame: &CheckedFrame,
        now_ms: u64,
    ) -> Result<Caller, CallerRefused> {
        let verified = open(&frame.proof.statement).map_err(|_| CallerRefused::Unauthenticated)?;
        let statement = verified.statement();
        if !matches!(statement.body(), StatementBody::EnterpriseCall { .. }) {
            return Err(CallerRefused::Unauthenticated);
        }
        statement
            .current(now_ms)
            .map_err(|_| CallerRefused::Unauthenticated)?;
        let organization = statement.organization().clone();
        let Holding {
            record,
            keys,
            spent,
        } = self.holding(&organization, &frame.call, now_ms).await?;
        let claimed = accept_enterprise_call(
            &verified,
            &OrgTrust {
                organization: &organization,
                keys: &keys,
            },
            now_ms,
        )
        .map_err(|_| CallerRefused::Unauthenticated)?;
        let intent = match &frame.call {
            Call::Admin {
                expected, change, ..
            } => Some(admin_intent(record.id(), &self.audience, change, *expected)),
            _ => None,
        };
        let issued_at_ms = Milliseconds::new(statement.issued_at_ms())
            .map_err(|_| CallerRefused::Unauthenticated)?;
        let expected = CallerProof::expected(
            Observed {
                channel: *channel,
                audience: self.audience.clone(),
                request: frame.request,
                intent,
            },
            organization.clone(),
            issued_at_ms,
            frame.proof.nonce,
        );
        if claim(&expected) != claimed {
            return Err(CallerRefused::Unauthenticated);
        }
        if let Some(refusal) = spent {
            return Err(CallerRefused::Invite(refusal));
        }
        if !self.first_use(
            &organization,
            frame.proof.nonce,
            statement.until_ms(),
            now_ms,
        ) {
            return Err(CallerRefused::Unauthenticated);
        }
        match (&frame.call, intent) {
            (Call::Admin { session, .. }, Some(intent)) => {
                self.admin(&record, organization, session, &intent, now_ms)
                    .await
            }
            _ => Ok(Caller::Organization(organization)),
        }
    }
}
