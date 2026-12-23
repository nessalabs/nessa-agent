use std::sync::Arc;

use nessa_auth::application::group_admin::OwnerWorkStores;
use nessa_auth::application::org_publication::OrganizationRegistry;
use nessa_gateway::live_docs::DocHub;
use nessa_gateway::product::visitor::VisitorRuntime;
use nessa_gateway::product::ProductRouteState;
use nessa_gateway_frame::Routes;
use nessa_gateway_people::{
    AttestArea, EnterpriseArea, GroupsArea, OrgAttest, OrgPolicyArea, OwnersArea, PeopleArea,
    Roster, RuleFollower, WhoReaches,
};

pub(super) fn people(
    product: &ProductRouteState,
    owned_work: OwnerWorkStores,
    roster: Option<Roster>,
    registry: Arc<dyn OrganizationRegistry>,
    attest: Option<OrgAttest>,
) -> Option<Routes> {
    let groups = product.accounts.groups.clone()?;
    let people = product.accounts.people.clone()?;
    let owners = OwnersArea {
        groups: groups.clone(),
    };
    let groups = GroupsArea {
        groups,
        owned_work,
        people: people.clone(),
        clock: product.clock.clone(),
        reaches: Arc::new(LiveDocuments(product.live_docs.clone())),
    };
    let people = PeopleArea {
        names: people,
        roster,
        clock: product.clock.clone(),
    };
    let enterprise = EnterpriseArea {
        linked: product.accounts.enterprise.clone(),
        access: product.access.clone(),
        clock: product.clock.clone(),
    };
    let org_policy = OrgPolicyArea {
        registry,
        linked: product.accounts.enterprise.clone(),
        follower: Arc::new(Visitors(product.accounts.visitor.clone())),
        clock: product.clock.clone(),
    };
    let attest = attest.map(|attest| AttestArea {
        attest,
        clock: product.clock.clone(),
    });
    let own = groups.routes().join(owners.routes()).join(people.routes());
    let own = own.join(enterprise.routes()).join(org_policy.routes());
    Some(own.join(attest.map_or_else(Routes::new, AttestArea::routes)))
}

struct LiveDocuments(Option<DocHub>);

impl WhoReaches for LiveDocuments {
    fn may_have_changed(&self) {
        if let Some(documents) = &self.0 {
            documents.ask_access_again();
        }
    }
}

struct Visitors(Option<Arc<VisitorRuntime>>);

impl RuleFollower for Visitors {
    fn rule_changed(&self) {
        if let Some(visitors) = &self.0 {
            visitors.roster.wake_sweep();
        }
    }
}
