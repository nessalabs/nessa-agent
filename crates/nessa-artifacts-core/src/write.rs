use crate::{MAX_ARTIFACT_BYTES, MAX_CHAT_BYTES, MAX_CHAT_LINKS, MAX_OWNER_BYTES, MAX_VERSIONS};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum WholeWriter {
    Agent,
    Person,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum WriteAsk {
    Publish,
    Whole {
        base: u32,
        by: WholeWriter,
        replaces: bool,
    },
    Patch {
        from: u32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum Target {
    New,
    Missing,
    Listed {
        newest: u32,
        document: bool,
        same_bytes: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct Held {
    pub artifact: u64,
    pub chat: u64,
    pub owner: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct Room {
    pub size: u64,
    pub held: Held,
    pub chat_links: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct Receipt<K> {
    pub answer: K,
    pub same_ask: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct Standing<K> {
    pub chat_gone: bool,
    pub kept: Option<Receipt<K>>,
    pub comment_gone: bool,
    pub target: Target,
    pub room: Room,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum Refusal {
    ChatGone,
    RequestConflict,
    NotFound,
    CommentGone,
    Stale,
    Moved,
    ReplaceRequired,
    NotADocument,
    VersionCap,
    Quota,
    OwnerFull,
    LinksFull,
    FolderGone,
    FolderLoop,
    FoldersFull,
    OtherOwner,
    KindChanged,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum WriteDecision<K> {
    Answered(K),
    Unchanged { newest: u32 },
    Create,
    Add { version: u32 },
    Refused(Refusal),
}

pub fn decide_write<K>(ask: WriteAsk, standing: Standing<K>) -> WriteDecision<K> {
    if standing.chat_gone {
        return WriteDecision::Refused(Refusal::ChatGone);
    }
    if let Some(kept) = standing.kept {
        return if kept.same_ask {
            WriteDecision::Answered(kept.answer)
        } else {
            WriteDecision::Refused(Refusal::RequestConflict)
        };
    }
    let room = standing.room;
    match standing.target {
        Target::Missing => WriteDecision::Refused(Refusal::NotFound),
        Target::New => match ask {
            WriteAsk::Publish => create(room),
            WriteAsk::Whole { .. } | WriteAsk::Patch { .. } => {
                WriteDecision::Refused(Refusal::NotFound)
            }
        },
        Target::Listed {
            newest,
            document,
            same_bytes,
        } => {
            if let Err(refusal) = admits(ask, newest, document, same_bytes) {
                return WriteDecision::Refused(refusal);
            }
            if standing.comment_gone {
                return WriteDecision::Refused(Refusal::CommentGone);
            }
            if same_bytes {
                return WriteDecision::Unchanged { newest };
            }
            if newest >= MAX_VERSIONS {
                return WriteDecision::Refused(Refusal::VersionCap);
            }
            match fits(room.size, room.held) {
                Err(refusal) => WriteDecision::Refused(refusal),
                Ok(()) => WriteDecision::Add {
                    version: newest + 1,
                },
            }
        }
    }
}

fn admits(ask: WriteAsk, newest: u32, document: bool, same_bytes: bool) -> Result<(), Refusal> {
    match ask {
        WriteAsk::Publish if document && !same_bytes => Err(Refusal::ReplaceRequired),
        WriteAsk::Publish => Ok(()),
        WriteAsk::Whole {
            by: WholeWriter::Person,
            ..
        }
        | WriteAsk::Patch { .. }
            if !document =>
        {
            Err(Refusal::NotADocument)
        }
        WriteAsk::Whole { base, .. } if base != newest => Err(Refusal::Stale),
        WriteAsk::Whole {
            by: WholeWriter::Agent,
            replaces: false,
            ..
        } if document => Err(Refusal::ReplaceRequired),
        WriteAsk::Whole { .. } => Ok(()),
        WriteAsk::Patch { from } if from != newest => Err(Refusal::Moved),
        WriteAsk::Patch { .. } => Ok(()),
    }
}

fn create<K>(room: Room) -> WriteDecision<K> {
    if room.chat_links >= MAX_CHAT_LINKS {
        return WriteDecision::Refused(Refusal::LinksFull);
    }
    let held = Held {
        artifact: 0,
        ..room.held
    };
    match fits(room.size, held) {
        Err(refusal) => WriteDecision::Refused(refusal),
        Ok(()) => WriteDecision::Create,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoomLeft {
    pub versions: u32,
    pub bytes: u64,
}

pub fn room_left(newest: u32, held: Held) -> RoomLeft {
    RoomLeft {
        versions: MAX_VERSIONS.saturating_sub(newest),
        bytes: MAX_ARTIFACT_BYTES
            .saturating_sub(held.artifact)
            .min(MAX_CHAT_BYTES.saturating_sub(held.chat))
            .min(MAX_OWNER_BYTES.saturating_sub(held.owner)),
    }
}

fn fits(size: u64, held: Held) -> Result<(), Refusal> {
    let within = |held: u64, most: u64| held.checked_add(size).is_some_and(|total| total <= most);
    if !within(held.artifact, MAX_ARTIFACT_BYTES) || !within(held.chat, MAX_CHAT_BYTES) {
        return Err(Refusal::Quota);
    }
    if !within(held.owner, MAX_OWNER_BYTES) {
        return Err(Refusal::OwnerFull);
    }
    Ok(())
}
