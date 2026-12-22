use std::collections::VecDeque;

use ring::digest::{digest, SHA256};

const MOST_REQUESTS: usize = 256;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Request {
    pub(super) account: String,
    pub(super) principal: String,
    pub(super) id: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Before {
    Never,
    NotKnown,
    Refused,
    Done,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct ForSomethingElse;

struct Asked {
    request: Request,
    what: [u8; 32],
    ended: Before,
}

#[derive(Default)]
pub(super) struct Requests {
    asked: VecDeque<Asked>,
}

pub(super) fn digest_of(what: &str) -> [u8; 32] {
    let mut bytes = [0; 32];
    bytes.copy_from_slice(digest(&SHA256, what.as_bytes()).as_ref());
    bytes
}

impl Requests {
    pub(super) fn starts(
        &mut self,
        request: &Request,
        what: [u8; 32],
    ) -> Result<Before, ForSomethingElse> {
        if let Some(asked) = self.asked.iter().find(|one| one.request == *request) {
            return if asked.what == what {
                Ok(asked.ended)
            } else {
                Err(ForSomethingElse)
            };
        }
        if self.asked.len() == MOST_REQUESTS {
            self.asked.pop_front();
        }
        self.asked.push_back(Asked {
            request: request.clone(),
            what,
            ended: Before::NotKnown,
        });
        Ok(Before::Never)
    }

    pub(super) fn ends(&mut self, request: &Request, ended: Before) {
        if let Some(asked) = self.asked.iter_mut().find(|one| one.request == *request) {
            asked.ended = ended;
        }
    }
}
