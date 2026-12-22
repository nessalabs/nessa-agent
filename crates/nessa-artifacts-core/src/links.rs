use crate::{Refusal, MAX_CHAT_LINKS};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct LinkFacts {
    pub chat_gone: bool,
    pub artifact_there: bool,
    pub linked: bool,
    pub chat_links: u64,
    pub name_taken: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkDecision {
    Unchanged,
    Link { named: bool },
    Refused(Refusal),
}

pub fn decide_link(facts: LinkFacts) -> LinkDecision {
    if facts.chat_gone {
        LinkDecision::Refused(Refusal::ChatGone)
    } else if !facts.artifact_there {
        LinkDecision::Refused(Refusal::NotFound)
    } else if facts.linked {
        LinkDecision::Unchanged
    } else if facts.chat_links >= MAX_CHAT_LINKS {
        LinkDecision::Refused(Refusal::LinksFull)
    } else {
        LinkDecision::Link {
            named: !facts.name_taken,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct ReleaseFacts {
    pub delete_asked: bool,
    pub same_owner: bool,
    pub other_chats: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Release {
    Unlink,
    Delete,
}

pub fn decide_release(facts: ReleaseFacts) -> Release {
    if facts.delete_asked && facts.same_owner && facts.other_chats == 0 {
        Release::Delete
    } else {
        Release::Unlink
    }
}
