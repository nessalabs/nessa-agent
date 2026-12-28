use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth::application::ports::Clock;
use nessa_auth::{
    application::org_publication::OrganizationRegistry,
    application::org_publication::RuleChangeError, application::org_publication::RuleChangeRequest,
};
use nessa_auth::{domain::DirectoryListing, domain::OrganizationRule as Rule};
use nessa_contract_people::methods::{
    OrganizationGetPolicy, OrganizationGetPolicyError, OrganizationSetPolicy,
    OrganizationSetPolicyError,
};
use nessa_contract_people::shapes::{
    OrganizationDirectoryListing, OrganizationGetPolicyResult, OrganizationRule,
    OrganizationSetPolicyParams, OrganizationSetPolicyResult,
};
use nessa_enterprise::domain::OrgPolicy;
use nessa_enterprise::link::application::LinkedOrganization;
use nessa_enterprise::link::publication::rule_of;
use nessa_gateway_frame::{Caller, Handle, Refused, Routes};
use nessa_product_values::{NoParams, SharedRefusal};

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
            .on::<OrganizationGetPolicy, _>(&area)
            .on::<OrganizationSetPolicy, _>(&area)
    }

    fn rule_unless_chosen(&self) -> Rule {
        let linked = self.linked.as_ref();
        let view = linked.and_then(|linked| linked.link.cache().held());
        rule_of(view.map_or(OrgPolicy::OPEN, |view| view.policy()))
    }
}

#[async_trait]
impl Handle<OrganizationGetPolicy> for OrgPolicyArea {
    async fn handle(
        &self,
        caller: &Caller,
        _: NoParams,
    ) -> Result<OrganizationGetPolicyResult, Refused<OrganizationGetPolicyError>> {
        let held = self.registry.snapshot(caller.organization()).await;
        let held = held.map_err(|_| Refused::Shared(SharedRefusal::Unavailable))?;
        let rule = held.rule.unwrap_or_else(|| self.rule_unless_chosen());
        Ok(OrganizationGetPolicyResult {
            revision: held.revision,
            rule: wire_rule(rule),
            chosen: held.rule.is_some(),
        })
    }
}

#[async_trait]
impl Handle<OrganizationSetPolicy> for OrgPolicyArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: OrganizationSetPolicyParams,
    ) -> Result<OrganizationSetPolicyResult, Refused<OrganizationSetPolicyError>> {
        let request = RuleChangeRequest {
            organization: caller.organization().clone(),
            initiator: caller.principal().clone(),
            base_revision: params.if_revision,
            rule: params.rule.as_ref().map(stored_rule),
            at: self.clock.unix_seconds(),
        };
        let set = self.registry.set_rule(request).await;
        if matches!(set, Ok(_) | Err(RuleChangeError::Unavailable)) {
            self.follower.rule_changed();
        }
        let revision = set.map_err(|error| match error {
            RuleChangeError::RevisionConflict { revision } => {
                Refused::Shared(SharedRefusal::RevisionMoved {
                    revision: Some(revision),
                })
            }
            RuleChangeError::NotMember => Refused::Shared(SharedRefusal::NotAllowed),
            RuleChangeError::Capacity => {
                Refused::Because(OrganizationSetPolicyError::OrganizationPolicyLimitReached)
            }
            RuleChangeError::Unavailable => Refused::UnknownShared(SharedRefusal::Unavailable),
        })?;
        Ok(OrganizationSetPolicyResult { revision })
    }
}

fn wire_rule(rule: Rule) -> OrganizationRule {
    OrganizationRule {
        directory: match rule.directory {
            DirectoryListing::Listed => OrganizationDirectoryListing::Listed,
            DirectoryListing::Hidden => OrganizationDirectoryListing::Hidden,
        },
        sharing_out: rule.sharing_out,
        sharing_in: rule.sharing_in,
    }
}

pub(crate) fn stored_rule(rule: &OrganizationRule) -> Rule {
    Rule {
        directory: match rule.directory {
            OrganizationDirectoryListing::Listed => DirectoryListing::Listed,
            OrganizationDirectoryListing::Hidden => DirectoryListing::Hidden,
        },
        sharing_out: rule.sharing_out,
        sharing_in: rule.sharing_in,
    }
}
