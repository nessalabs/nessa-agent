use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth::application::org_publication::{
    OrganizationRegistry, RuleChangeError, RuleChangeRequest,
};
use nessa_auth::application::ports::Clock;
use nessa_auth::domain::{DirectoryListing, OrganizationRule};
use nessa_enterprise::domain::OrgPolicy;
use nessa_enterprise::link::application::LinkedOrganization;
use nessa_enterprise::link::publication::rule_of;
use nessa_gateway_frame::{Caller, Handle, Refused, Routes};
use nessa_product_values::{NoParams, SharedRefusal};
use nessa_protocol::product::generated::{
    OrgDirectoryListing, OrgPolicyGetResult, OrgPolicySetParams, OrgPolicySetResult, OrgRule,
};
use nessa_protocol::product::methods::{
    OrgPolicyGet, OrgPolicyGetError, OrgPolicySet, OrgPolicySetError,
};

pub trait RuleFollower: Send + Sync {
    fn rule_changed(&self);
}

pub struct OrgPolicyArea {
    pub registry: Arc<dyn OrganizationRegistry>,
    pub linked: Option<Arc<LinkedOrganization>>,
    pub follower: Arc<dyn RuleFollower>,
    pub clock: Arc<dyn Clock>,
}

impl OrgPolicyArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<OrgPolicyGet, _>(&area)
            .on::<OrgPolicySet, _>(&area)
    }

    fn rule_unless_chosen(&self) -> OrganizationRule {
        let linked = self.linked.as_ref();
        let view = linked.and_then(|linked| linked.link.cache().held());
        rule_of(view.map_or(OrgPolicy::OPEN, |view| view.policy()))
    }
}

#[async_trait]
impl Handle<OrgPolicyGet> for OrgPolicyArea {
    async fn handle(
        &self,
        caller: &Caller,
        _: NoParams,
    ) -> Result<OrgPolicyGetResult, Refused<OrgPolicyGetError>> {
        let held = self.registry.snapshot(caller.organization()).await;
        let held = held.map_err(|_| Refused::Because(OrgPolicyGetError::OrgPolicyUnavailable))?;
        let rule = held.rule.unwrap_or_else(|| self.rule_unless_chosen());
        Ok(OrgPolicyGetResult {
            revision: held.revision,
            rule: wire_rule(rule),
            chosen: held.rule.is_some(),
        })
    }
}

#[async_trait]
impl Handle<OrgPolicySet> for OrgPolicyArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: OrgPolicySetParams,
    ) -> Result<OrgPolicySetResult, Refused<OrgPolicySetError>> {
        let request = RuleChangeRequest {
            organization: caller.organization().clone(),
            initiator: caller.principal().clone(),
            base_revision: params.revision,
            rule: params.rule.as_ref().map(stored_rule),
            at: self.clock.unix_seconds(),
        };
        let set = self.registry.set_rule(request).await;
        if matches!(set, Ok(_) | Err(RuleChangeError::Unavailable)) {
            self.follower.rule_changed();
        }
        let revision = set.map_err(|error| match error {
            RuleChangeError::RevisionConflict { revision } => {
                Refused::Shared(SharedRefusal::RevisionMoved { revision })
            }
            RuleChangeError::NotMember => Refused::Shared(SharedRefusal::NotAllowed),
            RuleChangeError::Capacity => Refused::Because(OrgPolicySetError::OrgPolicyCapacity),
            RuleChangeError::Unavailable => {
                Refused::Unknown(OrgPolicySetError::OrgPolicyUnavailable)
            }
        })?;
        Ok(OrgPolicySetResult { revision })
    }
}

fn wire_rule(rule: OrganizationRule) -> OrgRule {
    OrgRule {
        directory: match rule.directory {
            DirectoryListing::Listed => OrgDirectoryListing::Listed,
            DirectoryListing::Hidden => OrgDirectoryListing::Hidden,
        },
        sharing_out: rule.sharing_out,
        sharing_in: rule.sharing_in,
    }
}

pub(crate) fn stored_rule(rule: &OrgRule) -> OrganizationRule {
    OrganizationRule {
        directory: match rule.directory {
            OrgDirectoryListing::Listed => DirectoryListing::Listed,
            OrgDirectoryListing::Hidden => DirectoryListing::Hidden,
        },
        sharing_out: rule.sharing_out,
        sharing_in: rule.sharing_in,
    }
}
