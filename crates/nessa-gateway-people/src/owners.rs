use std::sync::Arc;

use async_trait::async_trait;
use nessa_auth::{
    application::group_admin::GroupAdmin, application::group_admin::OwnerReach,
    application::group_admin::ReachedGroup, application::group_admin::ReachingPerson,
};
use nessa_auth::{domain::OwnerRef, domain::PrincipalId};
use nessa_contract_people::methods::{
    OwnersList, OwnersListError, OwnersListPeople, OwnersListPeopleError,
};
use nessa_contract_people::shapes::{
    OwnerChoice, OwnerPerson, OwnersListPeopleParams, OwnersListPeopleResult, OwnersListResult,
};
use nessa_gateway_frame::{fit, Caller, Handle, Refused, Routes};
use nessa_product_values::shapes::WorkOwner;
use nessa_product_values::{NoParams, SharedRefusal};

use nessa_protocol::protocol::LISTED_ROOM_BYTES;

const MAX_PEOPLE: usize = 128;

pub struct OwnersArea {
    pub groups: Arc<dyn GroupAdmin>,
}

impl OwnersArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<OwnersList, _>(&area)
            .on::<OwnersListPeople, _>(&area)
    }

    async fn reach<E>(&self, caller: &Caller) -> Result<OwnerReach, Refused<E>> {
        let reach = self
            .groups
            .owners(caller.organization(), caller.principal())
            .await;
        reach.map_err(|error| {
            Refused::Shared(if error.is_momentary() {
                SharedRefusal::Unavailable
            } else {
                SharedRefusal::NotAllowed
            })
        })
    }
}

#[async_trait]
impl Handle<OwnersList> for OwnersArea {
    async fn handle(
        &self,
        caller: &Caller,
        _: NoParams,
    ) -> Result<OwnersListResult, Refused<OwnersListError>> {
        Ok(choices(caller.principal(), self.reach(caller).await?))
    }
}

#[async_trait]
impl Handle<OwnersListPeople> for OwnersArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: OwnersListPeopleParams,
    ) -> Result<OwnersListPeopleResult, Refused<OwnersListPeopleError>> {
        let owner = OwnerRef::parse(&params.owner.kind, &params.owner.id)
            .ok_or(Refused::Shared(SharedRefusal::InvalidRequest))?;
        let people = who_reaches(&owner, caller.principal(), self.reach(caller).await?)
            .ok_or(Refused::Shared(SharedRefusal::NotAllowed))?;
        let (items, complete) = fit(people, MAX_PEOPLE, LISTED_ROOM_BYTES);
        Ok(OwnersListPeopleResult { items, complete })
    }
}

fn who_reaches(owner: &OwnerRef, you: &PrincipalId, reach: OwnerReach) -> Option<Vec<OwnerPerson>> {
    match owner {
        OwnerRef::Person(person) if person == you => Some(vec![OwnerPerson {
            principal_id: you.as_str().to_owned(),
            display_name: your_name(&reach),
            you: true,
        }]),
        OwnerRef::Person(_) => None,
        OwnerRef::Group(id) => {
            let group = reach.groups.into_iter().find(|group| &group.id == id)?;
            Some(you_first(group.people))
        }
    }
}

fn your_name(reach: &OwnerReach) -> Option<String> {
    let mut people = reach.groups.iter().flat_map(|group| &group.people);
    let name = people.find(|person| person.you)?.name.as_ref()?;
    Some(name.as_str().to_owned())
}

fn choices(you: &PrincipalId, reach: OwnerReach) -> OwnersListResult {
    let mut groups: Vec<ReachedGroup> = reach.groups;
    groups.sort_by(|a, b| {
        b.depth
            .cmp(&a.depth)
            .then_with(|| a.name.as_str().cmp(b.name.as_str()))
    });
    let mut owners = vec![OwnerChoice {
        owner: WorkOwner {
            kind: "person".to_owned(),
            id: you.as_str().to_owned(),
        },
        name: None,
        people: 1,
    }];
    owners.extend(groups.into_iter().map(|group| OwnerChoice {
        people: u64::try_from(group.people.len()).unwrap_or(u64::MAX),
        name: Some(group.name.as_str().to_owned()),
        owner: WorkOwner {
            kind: "group".to_owned(),
            id: group.id.as_str().to_owned(),
        },
    }));
    OwnersListResult {
        revision: reach.revision,
        items: owners,
    }
}

fn you_first(mut people: Vec<ReachingPerson>) -> Vec<OwnerPerson> {
    people.sort_by_key(|person| !person.you);
    people
        .into_iter()
        .map(|person| OwnerPerson {
            principal_id: person.principal.as_str().to_owned(),
            display_name: person.name.map(|name| name.as_str().to_owned()),
            you: person.you,
        })
        .collect()
}
