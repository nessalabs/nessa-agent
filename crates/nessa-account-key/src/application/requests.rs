use std::collections::VecDeque;

use ring::digest::{digest, SHA256};

const MOST_REQUESTS: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Asked {
    New,
    DoneBefore,
    ForSomethingElse,
}

#[derive(Default)]
pub(super) struct Requests {
    done: VecDeque<([String; 3], [u8; 32])>,
}

pub(super) fn digest_of(what: &str) -> [u8; 32] {
    let mut bytes = [0; 32];
    bytes.copy_from_slice(digest(&SHA256, what.as_bytes()).as_ref());
    bytes
}

impl Requests {
    pub(super) fn asked(&self, by: &[String; 3], what: &[u8; 32]) -> Asked {
        match self.done.iter().find(|(asked_by, _)| asked_by == by) {
            None => Asked::New,
            Some((_, done)) if done == what => Asked::DoneBefore,
            Some(_) => Asked::ForSomethingElse,
        }
    }

    pub(super) fn done(&mut self, by: [String; 3], what: [u8; 32]) {
        if self.done.len() == MOST_REQUESTS {
            self.done.pop_front();
        }
        self.done.push_back((by, what));
    }
}
