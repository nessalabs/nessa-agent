use super::{ListedMember, MemberList};
use crate::application::hosted_people::{
    HostedPeopleError, InviteRequest, MemberManagement, ProviderInvite,
};
use crate::application::identity_verifier::{ExternalProfile, ExternalRole};
use crate::application::ports::{AccessError, Clock, PortFuture};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;

pub(crate) const LIST_ISSUER: &str = "https://idp.example";

pub(crate) struct FixedClock(pub(crate) u64);

impl Clock for FixedClock {
    fn unix_milliseconds(&self) -> u64 {
        self.0 * 1000
    }
}

pub(crate) fn listed(subject: &str, role: ExternalRole, name: Option<&str>) -> ListedMember {
    ListedMember {
        subject: subject.to_owned(),
        role,
        profile: ExternalProfile {
            display_name: name.map(str::to_owned),
            email: None,
        },
    }
}

fn only_admin(members: &[ListedMember], subject: &str) -> Result<(), HostedPeopleError> {
    let admins = || {
        members
            .iter()
            .filter(|each| each.role == ExternalRole::Admin)
    };
    if admins().any(|each| each.subject == subject) && admins().count() == 1 {
        Err(HostedPeopleError::LastAdmin)
    } else {
        Ok(())
    }
}

pub(crate) enum Scripted {
    Current,
    Torn(Vec<ListedMember>),
    Failing,
}

#[derive(Default)]
pub(crate) struct MemoryList {
    members: Mutex<Vec<ListedMember>>,
    script: Mutex<VecDeque<Scripted>>,
    pub(crate) reads: AtomicUsize,
    invited: Mutex<Vec<ProviderInvite>>,
    disabled: Mutex<Vec<ListedMember>>,
    invites_made: AtomicUsize,
    pub(crate) refusing: AtomicBool,
}

impl MemoryList {
    pub(crate) fn set(&self, member: ListedMember) {
        let mut members = self.members.lock().unwrap();
        members.retain(|each| each.subject != member.subject);
        members.push(member);
    }

    pub(crate) fn remove(&self, subject: &str) {
        self.members
            .lock()
            .unwrap()
            .retain(|each| each.subject != subject);
    }

    pub(crate) fn script(&self, answers: Vec<Scripted>) {
        *self.script.lock().unwrap() = answers.into();
    }

    pub(crate) fn accept(&self, email: &str) -> Option<String> {
        let mut invited = self.invited.lock().unwrap();
        let at = invited
            .iter()
            .position(|invite| invite.email.as_str() == email)?;
        let invite = invited.remove(at);
        self.set(ListedMember {
            subject: invite.subject.clone(),
            role: invite.role,
            profile: ExternalProfile {
                display_name: invite.display_name.map(|name| name.as_str().to_owned()),
                email: Some(invite.email.as_str().to_owned()),
            },
        });
        Some(invite.subject)
    }

    fn open(&self) -> Result<(), HostedPeopleError> {
        if self.refusing.load(Ordering::SeqCst) {
            Err(HostedPeopleError::Unavailable)
        } else {
            Ok(())
        }
    }

    fn manage_remove(&self, subject: &str) -> Result<(), HostedPeopleError> {
        self.open()?;
        let mut members = self.members.lock().unwrap();
        only_admin(&members, subject)?;
        let mut disabled = self.disabled.lock().unwrap();
        match members.iter().position(|each| each.subject == subject) {
            Some(at) => {
                disabled.push(members.remove(at));
                Ok(())
            }
            None if disabled.iter().any(|each| each.subject == subject) => Ok(()),
            None => Err(HostedPeopleError::NotFound),
        }
    }

    fn manage_restore(&self, subject: &str, role: ExternalRole) -> Result<(), HostedPeopleError> {
        self.open()?;
        let mut members = self.members.lock().unwrap();
        let mut disabled = self.disabled.lock().unwrap();
        match disabled.iter().position(|each| each.subject == subject) {
            Some(at) => {
                let mut member = disabled.remove(at);
                member.role = role;
                members.push(member);
                Ok(())
            }
            None if members.iter().any(|each| each.subject == subject) => {
                Err(HostedPeopleError::Conflict)
            }
            None => Err(HostedPeopleError::NotFound),
        }
    }

    fn manage_role(&self, subject: &str, role: ExternalRole) -> Result<(), HostedPeopleError> {
        self.open()?;
        let mut members = self.members.lock().unwrap();
        let disabled = self.disabled.lock().unwrap();
        if role == ExternalRole::Member {
            only_admin(&members, subject)?;
        }
        match members.iter_mut().find(|each| each.subject == subject) {
            Some(member) => {
                member.role = role;
                Ok(())
            }
            None if disabled.iter().any(|each| each.subject == subject) => {
                Err(HostedPeopleError::Conflict)
            }
            None => Err(HostedPeopleError::NotFound),
        }
    }

    fn manage_invite(&self, request: &InviteRequest) -> Result<String, HostedPeopleError> {
        self.open()?;
        let mut invited = self.invited.lock().unwrap();
        if let Some(waiting) = invited
            .iter_mut()
            .find(|invite| invite.email == request.email)
        {
            waiting.role = request.role;
            return Ok(waiting.subject.clone());
        }
        let subject = format!(
            "invited-{}",
            self.invites_made.fetch_add(1, Ordering::SeqCst) + 1
        );
        invited.push(ProviderInvite {
            subject: subject.clone(),
            email: request.email.clone(),
            role: request.role,
            display_name: request.display_name.clone(),
            at: 0,
        });
        Ok(subject)
    }

    fn manage_withdraw(&self, subject: &str) -> Result<(), HostedPeopleError> {
        self.open()?;
        let mut invited = self.invited.lock().unwrap();
        let before = invited.len();
        invited.retain(|invite| invite.subject != subject);
        if invited.len() == before {
            Err(HostedPeopleError::NotFound)
        } else {
            Ok(())
        }
    }
}

impl MemberManagement for MemoryList {
    fn issuer(&self) -> &str {
        LIST_ISSUER
    }

    fn invite<'a>(
        &'a self,
        request: &'a InviteRequest,
    ) -> PortFuture<'a, String, HostedPeopleError> {
        Box::pin(async move { self.manage_invite(request) })
    }

    fn invited(&self) -> PortFuture<'_, Vec<ProviderInvite>, HostedPeopleError> {
        Box::pin(async move {
            self.open()?;
            Ok(self.invited.lock().unwrap().clone())
        })
    }

    fn withdraw<'a>(&'a self, subject: &'a str) -> PortFuture<'a, (), HostedPeopleError> {
        Box::pin(async move { self.manage_withdraw(subject) })
    }

    fn remove<'a>(&'a self, subject: &'a str) -> PortFuture<'a, (), HostedPeopleError> {
        Box::pin(async move { self.manage_remove(subject) })
    }

    fn restore<'a>(
        &'a self,
        subject: &'a str,
        role: ExternalRole,
    ) -> PortFuture<'a, (), HostedPeopleError> {
        Box::pin(async move { self.manage_restore(subject, role) })
    }

    fn set_role<'a>(
        &'a self,
        subject: &'a str,
        role: ExternalRole,
    ) -> PortFuture<'a, (), HostedPeopleError> {
        Box::pin(async move { self.manage_role(subject, role) })
    }
}

impl MemberList for MemoryList {
    fn list<'a>(&'a self, _organization: &'a str, _now: u64) -> PortFuture<'a, Vec<ListedMember>> {
        Box::pin(async move {
            self.reads.fetch_add(1, Ordering::SeqCst);
            match self.script.lock().unwrap().pop_front() {
                Some(Scripted::Torn(members)) => Ok(members),
                Some(Scripted::Failing) => Err(AccessError::Unavailable),
                Some(Scripted::Current) | None => Ok(self.members.lock().unwrap().clone()),
            }
        })
    }

    fn issuer(&self) -> &str {
        LIST_ISSUER
    }
}
