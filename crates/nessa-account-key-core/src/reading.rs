#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seen {
    pub version: u32,
    pub revision: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Offered {
    pub version: u32,
    pub revision: u64,
    pub same_public_key: bool,
    pub same_record: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reading {
    Same,
    Newer,
    FollowTheChain,
    Older,
    Refused,
}

#[must_use]
pub fn read_record(seen: Seen, offered: Offered) -> Reading {
    if offered.version < seen.version || offered.revision < seen.revision {
        return Reading::Older;
    }
    let newer = offered.revision > seen.revision;
    if offered.version == seen.version {
        return match (offered.same_public_key, newer) {
            (true, true) => Reading::Newer,
            (true, false) if offered.same_record => Reading::Same,
            _ => Reading::Refused,
        };
    }
    if newer {
        Reading::FollowTheChain
    } else {
        Reading::Refused
    }
}
