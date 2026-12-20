use async_trait::async_trait;
use nessa_auth::application::ports::Clock;
use nessa_auth::domain::{OrganizationId, PersonName};
use nessa_enterprise::application::{
    apply_answer, bind_answer, feed_answer, ApplyAnswer, AuthorityApply, AuthorityCalls,
    AuthorityFeed, Call, Caller, EnterpriseIdSource, FeedAnswer, OrgBindAnswer,
};
use nessa_enterprise::domain::{
    Binding, Change, EnterpriseId, HeldMark, InviteId, PersonId, Refusal, VerifiedEmail,
};
use std::sync::Arc;

pub struct InProcessFeed {
    calls: Arc<AuthorityCalls>,
    clock: Arc<dyn Clock>,
}

impl InProcessFeed {
    pub fn new(calls: Arc<AuthorityCalls>, clock: Arc<dyn Clock>) -> Self {
        Self { calls, clock }
    }
}

#[async_trait]
impl AuthorityFeed for InProcessFeed {
    async fn view(&self, organization: &OrganizationId, after: Option<HeldMark>) -> FeedAnswer {
        let now_ms = self.clock.unix_milliseconds();
        feed_answer(
            self.calls
                .answer(
                    &Caller::Organization(organization.clone()),
                    Call::View {
                        organization: organization.clone(),
                        after,
                    },
                    now_ms,
                )
                .await,
        )
    }
}

pub struct InProcessApply {
    calls: Arc<AuthorityCalls>,
    clock: Arc<dyn Clock>,
}

impl InProcessApply {
    pub fn new(calls: Arc<AuthorityCalls>, clock: Arc<dyn Clock>) -> Self {
        Self { calls, clock }
    }
}

#[async_trait]
impl AuthorityApply for InProcessApply {
    async fn apply(&self, organization: &OrganizationId, change: Change) -> ApplyAnswer {
        let Some(call) = nessa_enterprise::application::organization_call(organization, change)
        else {
            return ApplyAnswer::Refused(Refusal::NotPermitted);
        };
        let now_ms = self.clock.unix_milliseconds();
        apply_answer(
            self.calls
                .answer(&Caller::Organization(organization.clone()), call, now_ms)
                .await,
        )
    }

    async fn bind(
        &self,
        organization: &OrganizationId,
        binding: Binding,
        email: Option<VerifiedEmail>,
        display_name: PersonName,
    ) -> OrgBindAnswer {
        let now_ms = self.clock.unix_milliseconds();
        bind_answer(
            self.calls
                .answer(
                    &Caller::Organization(organization.clone()),
                    Call::Bind {
                        binding,
                        email,
                        display_name,
                    },
                    now_ms,
                )
                .await,
        )
    }
}

pub struct InProcessAdmin {
    calls: Arc<AuthorityCalls>,
    organization: OrganizationId,
    clock: Arc<dyn Clock>,
}

impl InProcessAdmin {
    pub fn new(
        calls: Arc<AuthorityCalls>,
        organization: OrganizationId,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            calls,
            organization,
            clock,
        }
    }
}

#[async_trait]
impl nessa_enterprise::application::AuthorityAdmin for InProcessAdmin {
    async fn relay_admin(
        &self,
        enterprise: &EnterpriseId,
        caller: nessa_enterprise::application::AdminCaller<'_>,
        expected: nessa_enterprise::domain::Revision,
        change: nessa_enterprise::application::AdminChange,
    ) -> nessa_enterprise::application::AdminRelayAnswer {
        let nessa_enterprise::application::AdminCaller::Local(person) = caller else {
            return nessa_enterprise::application::AdminRelayAnswer::SessionInvalid;
        };
        let now_ms = self.clock.unix_milliseconds();
        nessa_enterprise::application::admin_relay_answer(
            self.calls
                .answer(
                    &Caller::Admin {
                        person,
                        via: self.organization.clone(),
                        enterprise: enterprise.clone(),
                    },
                    Call::Admin {
                        session: String::new(),
                        expected,
                        change,
                    },
                    now_ms,
                )
                .await,
            expected,
        )
    }

    async fn admin_people(
        &self,
        person: &PersonId,
        query: Option<&str>,
        after: Option<&PersonId>,
        standing: Option<nessa_enterprise::domain::Standing>,
    ) -> nessa_enterprise::application::AdminPeopleAnswer {
        let now_ms = self.clock.unix_milliseconds();
        nessa_enterprise::application::admin_people_answer(
            self.calls
                .answer(
                    &Caller::Organization(self.organization.clone()),
                    Call::AdminPeople {
                        person: person.clone(),
                        query: query.map(str::to_owned),
                        after: after.cloned(),
                        standing,
                    },
                    now_ms,
                )
                .await,
        )
    }

    fn authority_origin(&self) -> Option<nessa_types::http_origin::HttpOrigin> {
        None
    }
}

pub struct RandomIds;

fn token(prefix: &str) -> String {
    format!("{prefix}{}", uuid::Uuid::new_v4().simple())
}

impl EnterpriseIdSource for RandomIds {
    fn person_id(&self) -> PersonId {
        let mut bytes = [0u8; 17];
        bytes[..16].copy_from_slice(uuid::Uuid::new_v4().as_bytes());
        bytes[16] = uuid::Uuid::new_v4().as_bytes()[0];
        PersonId::from_random(bytes)
    }

    fn enterprise_id(&self) -> EnterpriseId {
        EnterpriseId::new(token("en_")).expect("a uuid token is a valid enterprise id")
    }

    fn invite_id(&self) -> InviteId {
        InviteId::new(token("in_")).expect("a uuid token is a valid invite id")
    }
}
