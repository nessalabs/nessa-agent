use nessa_cloud_contract::{
    InviteRequest, InviteRole, Member, MemberRoleRequest, MemberState, PageRole,
    RemoveMemberRequest,
};

use serde::{Deserialize, Serialize};

use super::kept::Asked;
use super::service::{Done, PageBuilders, MOST_PAGES};
use super::standing::of_page;
use super::{Action, Caller, Handed, KeyTurn};
use crate::domain::{request_id_for, BuildersProblem, PagesProblem};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PersonState {
    Joined,
    Invited,
    WaitingForKey,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PersonHere {
    pub member: Member,
    pub state: PersonState,
    pub check_code: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageOfPeople {
    pub people: Vec<PersonHere>,
    pub next: Option<String>,
}

fn role_slug(role: InviteRole) -> &'static str {
    match role {
        InviteRole::View => "view",
        InviteRole::Comment => "comment",
        InviteRole::Edit => "edit",
        InviteRole::Build => "build",
    }
}

fn page_role_slug(role: PageRole) -> &'static str {
    match role {
        PageRole::Owner => "owner",
        PageRole::Build => role_slug(InviteRole::Build),
        PageRole::Edit => role_slug(InviteRole::Edit),
        PageRole::Comment => role_slug(InviteRole::Comment),
        PageRole::View => role_slug(InviteRole::View),
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct PersonBefore {
    role: PageRole,
    account: Option<String>,
}

enum Holder {
    Account(String),
    NoAccountYet,
    NotOnTheList,
}

struct Before {
    person: Option<PersonBefore>,
    again: bool,
    finished: bool,
}

fn of_person(problem: PagesProblem) -> BuildersProblem {
    match problem {
        PagesProblem::NotFound => BuildersProblem::PersonNotFound,
        other => BuildersProblem::Pages(other),
    }
}

fn shown(member: Member, handed: &Handed) -> PersonHere {
    let has_account = member.state == MemberState::Joined;
    let code = match (handed, &member.account) {
        (Handed::To(people), Some(account)) => people.get(account).cloned(),
        _ => None,
    };
    let owner = member.role == PageRole::Owner;
    let state = match handed {
        _ if !has_account => PersonState::Invited,
        Handed::To(_) if code.is_none() && !owner => PersonState::WaitingForKey,
        _ => PersonState::Joined,
    };
    PersonHere {
        check_code: code.filter(|_| has_account && !owner),
        member,
        state,
    }
}

pub(super) fn member_of<'a>(everyone: &'a [Member], account: Option<&str>) -> Option<&'a Member> {
    let account = account?;
    everyone
        .iter()
        .find(|member| member.account.as_deref() == Some(account))
}

impl PageBuilders {
    pub async fn people(
        &self,
        page: &str,
        after: Option<&str>,
    ) -> Result<PageOfPeople, BuildersProblem> {
        let listed = self
            .parts
            .pages
            .members(page, after)
            .await
            .map_err(of_page)?;
        let handed = self.parts.keys.handed(page).await;
        Ok(PageOfPeople {
            people: listed
                .items
                .into_iter()
                .map(|member| shown(member, &handed))
                .collect(),
            next: listed.next,
        })
    }

    pub async fn everyone(&self, page: &str) -> Option<Vec<Member>> {
        let mut found = Vec::new();
        let mut after: Option<String> = None;
        for _ in 0..MOST_PAGES {
            let listed = self
                .parts
                .pages
                .members(page, after.as_deref())
                .await
                .ok()?;
            found.extend(listed.items);
            if listed.next.is_none() {
                return Some(found);
            }
            after = listed.next;
        }
        None
    }

    async fn person(&self, page: &str, member: Member) -> Done<PersonHere> {
        let handed = self.parts.keys.handed(page).await;
        let id = member.member.clone();
        Done::with(shown(member, &handed), id)
    }

    pub async fn invite(
        &self,
        caller: &Caller,
        request: &str,
        page: &str,
        email: &str,
        role: InviteRole,
    ) -> Result<PersonHere, BuildersProblem> {
        let action = Action::Invite {
            page: page.to_owned(),
            role: role_slug(role),
        };
        self.audited(caller, request, action, async {
            self.parts.shelf.may_open_up(caller, page).await?;
            let asked = InviteRequest {
                request_id: request_id_for("invite", page, request),
                email: email.to_owned(),
                role,
            };
            let member = self
                .parts
                .pages
                .invite(page, &asked)
                .await
                .map_err(of_page)?;
            self.parts.keys.people_changed(page).await;
            Ok(self.person(page, member).await)
        })
        .await
    }

    pub async fn set_role(
        &self,
        caller: &Caller,
        request: &str,
        page: &str,
        person: &str,
        change: u64,
        role: InviteRole,
    ) -> Result<PersonHere, BuildersProblem> {
        let action = |was| Action::SetRole {
            page: page.to_owned(),
            person: person.to_owned(),
            change,
            was,
            role: role_slug(role),
        };
        let asked_here = Asked::new(caller, request, &action(None))?;
        let mut before = self.person_before(&asked_here, page, person).await;
        if let Err(BuildersProblem::Pages(_)) = before {
            before = self.keep_before(&asked_here, None).await;
        }
        let was = before.as_ref().ok().and_then(|known| known.person.as_ref());
        let action = action(was.map(|was| page_role_slug(was.role)));
        self.audited(caller, request, action, async {
            self.parts.shelf.may_open_up(caller, page).await?;
            before?;
            let asked = MemberRoleRequest {
                request_id: request_id_for("set_role", page, request),
                revision: change,
                role,
            };
            let member = self
                .parts
                .pages
                .set_role(page, person, &asked)
                .await
                .map_err(of_person)?;
            self.parts.keys.people_changed(page).await;
            Ok(self.person(page, member).await)
        })
        .await
    }

    async fn person_before(
        &self,
        asked: &Asked,
        page: &str,
        person: &str,
    ) -> Result<Before, BuildersProblem> {
        if let Some(kept) = self.recall::<Option<PersonBefore>, ()>(asked).await? {
            return Ok(Before {
                person: kept.plan,
                again: true,
                finished: kept.answer.is_some(),
            });
        }
        let everyone = self
            .everyone(page)
            .await
            .ok_or(BuildersProblem::Pages(PagesProblem::Unavailable))?;
        let before = everyone
            .into_iter()
            .find(|member| member.member == person)
            .map(|member| PersonBefore {
                role: member.role,
                account: member.account,
            });
        self.keep_before(asked, before).await
    }

    async fn keep_before(
        &self,
        asked: &Asked,
        person: Option<PersonBefore>,
    ) -> Result<Before, BuildersProblem> {
        Ok(Before {
            person: self.begin(asked, &person).await?,
            again: false,
            finished: false,
        })
    }

    async fn account_now(
        &self,
        asked: &Asked,
        page: &str,
        person: &str,
        before: Option<PersonBefore>,
    ) -> Result<Holder, BuildersProblem> {
        if let Some(account) = before.and_then(|before| before.account) {
            return Ok(Holder::Account(account));
        }
        let everyone = self
            .everyone(page)
            .await
            .ok_or(BuildersProblem::Pages(PagesProblem::Unavailable))?;
        let Some(member) = everyone.into_iter().find(|member| member.member == person) else {
            return Ok(Holder::NotOnTheList);
        };
        let Some(account) = member.account else {
            return Ok(Holder::NoAccountYet);
        };
        let known = PersonBefore {
            role: member.role,
            account: Some(account.clone()),
        };
        self.forget(asked).await?;
        self.begin(asked, &Some(known)).await?;
        Ok(Holder::Account(account))
    }

    async fn is_off_the_list(&self, page: &str, person: &str) -> bool {
        self.everyone(page)
            .await
            .is_some_and(|everyone| everyone.iter().all(|member| member.member != person))
    }

    pub async fn remove_person(
        &self,
        caller: &Caller,
        request: &str,
        page: &str,
        person: &str,
        change: u64,
    ) -> Result<(), BuildersProblem> {
        let action = |was| Action::RemovePerson {
            page: page.to_owned(),
            person: person.to_owned(),
            change,
            was,
        };
        let asked_here = Asked::new(caller, request, &action(None))?;
        let before = self.person_before(&asked_here, page, person).await;
        let was = before.as_ref().ok().and_then(|known| known.person.as_ref());
        let was = was.map(|was| page_role_slug(was.role));
        self.audited(caller, request, action(was), async {
            let before = before?;
            if before.finished {
                return Ok(removed(None, None));
            }
            let asked = RemoveMemberRequest {
                request_id: request_id_for("remove_person", page, request),
                revision: change,
            };
            let turn = self.parts.keys.turn(page).await;
            let holder = self
                .account_now(&asked_here, page, person, before.person)
                .await?;
            match self.parts.pages.remove(page, person, &asked).await {
                Ok(()) => {}
                Err(PagesProblem::NotFound)
                    if before.again
                        && matches!(holder, Holder::Account(_))
                        && self.is_off_the_list(page, person).await => {}
                Err(problem) => return Err(of_person(problem)),
            }
            let left = match &holder {
                Holder::NotOnTheList => Some("key_holder_not_known"),
                Holder::NoAccountYet => None,
                Holder::Account(account) => {
                    let removed_before = before.again.then_some(person);
                    self.key_left(caller, page, turn.as_ref(), removed_before, account)
                        .await
                }
            };
            if left.is_none() {
                self.finish(&asked_here, &()).await;
            }
            let account = match holder {
                Holder::Account(account) => Some(account),
                Holder::NoAccountYet | Holder::NotOnTheList => None,
            };
            Ok(removed(account, left))
        })
        .await
    }

    async fn key_left(
        &self,
        caller: &Caller,
        page: &str,
        turn: &dyn KeyTurn,
        removed_before: Option<&str>,
        account: &str,
    ) -> Option<&'static str> {
        if let Some(person) = removed_before {
            let Some(everyone) = self.everyone(page).await else {
                return Some("invited_again_not_known");
            };
            let here = member_of(&everyone, Some(account));
            if here.is_some_and(|member| member.member != person) {
                return None;
            }
        }
        turn.take_back(caller, account).await.err()
    }
}

fn removed(account: Option<String>, left: Option<&'static str>) -> Done<()> {
    Done {
        answer: (),
        result: account,
        taken: None,
        left,
    }
}
