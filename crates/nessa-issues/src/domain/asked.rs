use nessa_auth_ports::domain::Owner;
use sha2::{Digest, Sha256};
use std::fmt::Write;

use super::{Actor, EntryId, IssueId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AskedFor([u8; 32]);

impl AskedFor {
    pub fn of(canonical: &[u8]) -> Self {
        Self(Sha256::digest(canonical).into())
    }

    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Named<Id> {
    pub id: Id,
    pub asked: AskedFor,
}

#[derive(Debug, Clone, Copy)]
pub struct Request<'a> {
    pub owner: &'a Owner,
    pub author: &'a Actor,
    pub id: &'a str,
}

impl Request<'_> {
    pub fn issue(&self, asked: AskedFor) -> Named<IssueId> {
        Named {
            id: IssueId::requested(&self.name("issue")),
            asked,
        }
    }

    pub fn comment(&self, asked: AskedFor) -> Named<EntryId> {
        Named {
            id: EntryId::requested(&self.name("comment")),
            asked,
        }
    }

    fn name(&self, makes: &str) -> String {
        let (author, app) = match self.author {
            Actor::Person(person) => (["person", person.as_str()], ""),
            Actor::App { app, person } => (["app", person.as_str()], app.as_str()),
            Actor::Thread(thread) => (["thread", thread.as_str()], ""),
            Actor::Tracker(source) => (["tracker", source.as_str()], ""),
        };
        let parts = [
            makes,
            self.owner.organization().as_str(),
            self.owner.subject().kind(),
            self.owner.subject().id(),
            author[0],
            author[1],
            app,
            self.id,
        ];
        let mut digest = Sha256::new();
        for part in parts {
            digest.update((part.len() as u64).to_be_bytes());
            digest.update(part.as_bytes());
        }
        digest.finalize()[..16]
            .iter()
            .fold(String::with_capacity(32), |mut hex, byte| {
                let _ = write!(hex, "{byte:02x}");
                hex
            })
    }
}
