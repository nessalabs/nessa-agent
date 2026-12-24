use std::cmp::Reverse;
use std::collections::{BTreeSet, HashMap};

use async_trait::async_trait;
use nessa_auth::application::group_admin::{GroupAdminError, GroupsView, ReachingPerson};
use nessa_auth::domain::{GroupId, GroupStatus, PrincipalId};
use nessa_contract_people::methods::SharesGetCandidates;
use nessa_contract_people::methods::SharesGetCandidatesError;
use nessa_contract_people::shapes::{
    OwnerPerson, ShareCandidateTeam, SharesGetCandidatesParams, SharesGetCandidatesResult,
};
use nessa_gateway_frame::{fit, Caller, Handle, Refused};
use nessa_product_values::SharedRefusal;
use nessa_protocol::protocol::LISTED_ROOM_BYTES;

use super::{acts_for, invalid, SharingArea};

const MOST_PEOPLE: usize = 128;
const MOST_TEAMS: usize = 256;

#[async_trait]
impl Handle<SharesGetCandidates> for SharingArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: SharesGetCandidatesParams,
    ) -> Result<SharesGetCandidatesResult, Refused<SharesGetCandidatesError>> {
        let needle = params.query.map(|query| query.to_lowercase());
        let matches = |text: &str| match &needle {
            Some(needle) => text.to_lowercase().contains(needle),
            None => true,
        };
        let organization = caller.organization();
        let reach = self.groups.owners(organization, acts_for(caller)).await;
        let reach = reach.map_err(|error| {
            if error.is_momentary() {
                unavailable()
            } else {
                invalid()
            }
        })?;
        let mut reach = reach.groups.into_iter();
        let everyone = reach.find(|group| group.depth == 0);
        let everyone = everyone.ok_or_else(unavailable)?;
        let view = self.groups.groups(organization).await;
        let view = view.map_err(|_: GroupAdminError| unavailable())?;

        let mut people = everyone.people.clone();
        people.retain(|person| {
            let name = person.name.as_ref();
            matches(person.principal.as_str()) || name.is_some_and(|name| matches(name.as_str()))
        });
        people.sort_by_cached_key(|person| {
            let name = person.name.as_ref();
            let name = name.map(|name| name.as_str().to_lowercase());
            (
                Reverse(person.you),
                name.is_none(),
                name,
                person.principal.clone(),
            )
        });
        let teams = Teams::new(&view, &everyone.people);
        let live = view.groups.iter().filter(|group| {
            group.organization == *organization && group.status == GroupStatus::Active
        });
        let found = live.filter(|group| matches(group.name.as_str()) || matches(group.id.as_str()));
        let mut found: Vec<_> = found
            .map(|group| ShareCandidateTeam {
                id: group.id.as_str().to_owned(),
                name: group.name.as_str().to_owned(),
                people: match group.parent {
                    None => everyone.people.len(),
                    Some(_) => teams.reached(&group.id),
                } as u64,
            })
            .collect();
        found.sort_by_cached_key(|team| (team.id != everyone.id.as_str(), team.name.clone()));
        Ok(fitted(people, found))
    }
}

fn unavailable() -> Refused<SharesGetCandidatesError> {
    Refused::Shared(SharedRefusal::Unavailable)
}

struct Teams<'a> {
    view: &'a GroupsView,
    people: BTreeSet<&'a PrincipalId>,
    inside: HashMap<&'a GroupId, Vec<&'a GroupId>>,
}

impl<'a> Teams<'a> {
    fn new(view: &'a GroupsView, people: &'a [ReachingPerson]) -> Self {
        let mut inside: HashMap<_, Vec<_>> = HashMap::new();
        for group in &view.groups {
            if let (Some(parent), GroupStatus::Active) = (&group.parent, group.status) {
                inside.entry(parent).or_default().push(&group.id);
            }
        }
        Self {
            view,
            people: people.iter().map(|person| &person.principal).collect(),
            inside,
        }
    }

    fn reached(&self, team: &GroupId) -> usize {
        let mut next = vec![team];
        let mut seen = BTreeSet::new();
        while let Some(team) = next.pop() {
            if seen.insert(team) {
                next.extend(self.inside.get(team).into_iter().flatten().copied());
            }
        }
        let members = self.view.members.iter();
        let reached = members
            .filter(|member| seen.contains(&member.group))
            .map(|member| &member.principal)
            .filter(|person| self.people.contains(person));
        reached.collect::<BTreeSet<_>>().len()
    }
}

fn fitted(
    people: Vec<ReachingPerson>,
    teams: Vec<ShareCandidateTeam>,
) -> SharesGetCandidatesResult {
    let (teams, all_teams) = fit(teams, MOST_TEAMS, LISTED_ROOM_BYTES / 2);
    let used = serde_json::to_vec(&teams).map_or(LISTED_ROOM_BYTES, |bytes| bytes.len());
    let people = people.into_iter().map(|person| OwnerPerson {
        principal_id: person.principal.as_str().to_owned(),
        display_name: person.name.map(|name| name.as_str().to_owned()),
        you: person.you,
    });
    let room = LISTED_ROOM_BYTES.saturating_sub(used);
    let (people, all_people) = fit(people.collect(), MOST_PEOPLE, room);
    SharesGetCandidatesResult {
        people,
        teams,
        complete: all_people && all_teams,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_largest_answer_fits_one_frame() {
        let longest = "\\".repeat(256);
        let name = "\u{1F600}".repeat(64);
        let person = ReachingPerson {
            principal: PrincipalId::new(&longest).unwrap(),
            name: nessa_auth::domain::PersonName::new(&name).ok(),
            you: false,
        };
        assert!(person.name.is_some());
        let team = || ShareCandidateTeam {
            id: longest.clone(),
            name: name.clone(),
            people: u64::MAX,
        };
        let answer = fitted(vec![person; 300], (0..300).map(|_| team()).collect());
        assert!(!answer.complete && !answer.people.is_empty() && !answer.teams.is_empty());
        let largest = nessa_protocol::protocol::MAX_PAYLOAD_BYTES as usize - 900;
        assert!(serde_json::to_vec(&answer).unwrap().len() <= largest);
    }
}
