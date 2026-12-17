use super::application::{ApplyAnswer, AuthorityApply, AuthorityFeed, BindAnswer, FeedAnswer};
use async_trait::async_trait;
use nessa_auth::application::ports::Clock;
use nessa_auth::domain::{OrganizationId, PersonName};
use nessa_enterprise::application::{
    Authority, BindAnswer as StoreBind, EnterpriseFeed, EnterpriseIdSource, EnterpriseSigner,
    EnterpriseStore, StoreAnswer, ViewAnswer,
};
use nessa_enterprise::domain::{
    Actor, Binding, Change, EnterpriseId, HeldMark, InviteId, PersonId, VerifiedEmail,
};
use std::sync::Arc;

pub struct InProcessFeed {
    authority: Arc<dyn EnterpriseFeed>,
    signer: Arc<dyn EnterpriseSigner>,
    clock: Arc<dyn Clock>,
}

impl InProcessFeed {
    pub fn new(
        authority: Arc<dyn EnterpriseFeed>,
        signer: Arc<dyn EnterpriseSigner>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            authority,
            signer,
            clock,
        }
    }
}

#[async_trait]
impl AuthorityFeed for InProcessFeed {
    async fn view(&self, organization: &OrganizationId, after: Option<HeldMark>) -> FeedAnswer {
        let now_ms = self.clock.unix_milliseconds();
        match self.authority.view(organization, after, now_ms).await {
            ViewAnswer::View(view) => match self.signer.sign(*view).await {
                Ok(signed) => FeedAnswer::View(Box::new(signed)),
                Err(_) => FeedAnswer::Unreachable,
            },
            ViewAnswer::NotModified => FeedAnswer::NotModified,
            ViewAnswer::NotHeld => FeedAnswer::NotHeld,
            ViewAnswer::Unavailable => FeedAnswer::Unreachable,
        }
    }
}

pub struct InProcessApply {
    authority: Authority,
    store: Arc<dyn EnterpriseStore>,
    clock: Arc<dyn Clock>,
}

impl InProcessApply {
    pub fn new(
        authority: Authority,
        store: Arc<dyn EnterpriseStore>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            authority,
            store,
            clock,
        }
    }

    async fn holder(&self, organization: &OrganizationId) -> Result<EnterpriseId, ApplyAnswer> {
        match self.store.holder_of(organization).await {
            Ok(Some(enterprise)) => Ok(enterprise),
            Ok(None) => Err(ApplyAnswer::Refused(
                nessa_enterprise::domain::Refusal::NotJoined,
            )),
            Err(_) => Err(ApplyAnswer::Unreachable),
        }
    }
}

#[async_trait]
impl AuthorityApply for InProcessApply {
    async fn apply(&self, organization: &OrganizationId, change: Change) -> ApplyAnswer {
        let enterprise = match self.holder(organization).await {
            Ok(enterprise) => enterprise,
            Err(answer) => return answer,
        };
        let actor = Actor::Organization(organization.clone());
        let now_ms = self.clock.unix_milliseconds();
        match self
            .authority
            .apply_current(&enterprise, &actor, &change, now_ms)
            .await
        {
            StoreAnswer::Committed(_) => ApplyAnswer::Committed,
            StoreAnswer::Unchanged => ApplyAnswer::Unchanged,
            StoreAnswer::Refused(refusal) => ApplyAnswer::Refused(refusal),
            StoreAnswer::Conflict => ApplyAnswer::Busy,
            StoreAnswer::UnknownEnterprise | StoreAnswer::Unavailable => ApplyAnswer::Unreachable,
        }
    }

    async fn bind(
        &self,
        organization: &OrganizationId,
        binding: Binding,
        email: Option<VerifiedEmail>,
        display_name: PersonName,
    ) -> BindAnswer {
        let enterprise = match self.holder(organization).await {
            Ok(enterprise) => enterprise,
            Err(ApplyAnswer::Refused(refusal)) => return BindAnswer::Refused(refusal),
            Err(_) => return BindAnswer::Unreachable,
        };
        let actor = Actor::Organization(organization.clone());
        let now_ms = self.clock.unix_milliseconds();
        match self
            .authority
            .bind(&enterprise, &actor, binding, email, display_name, now_ms)
            .await
        {
            Ok(person) => BindAnswer::Bound(person),
            Err(StoreBind::Refused(refusal)) => BindAnswer::Refused(refusal),
            Err(StoreBind::Busy) => BindAnswer::Busy,
            Err(StoreBind::UnknownEnterprise | StoreBind::Unavailable) => BindAnswer::Unreachable,
        }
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
