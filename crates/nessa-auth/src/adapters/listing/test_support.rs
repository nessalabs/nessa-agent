use super::{ListedMember, MemberList};
use crate::application::identity_verifier::{ExternalProfile, ExternalRole};
use crate::application::ports::{AccessError, Clock, PortFuture};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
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

impl MemberList for std::sync::Arc<MemoryList> {
    fn list<'a>(&'a self, organization: &'a str, now: u64) -> PortFuture<'a, Vec<ListedMember>> {
        self.as_ref().list(organization, now)
    }

    fn issuer(&self) -> &str {
        self.as_ref().issuer()
    }
}
