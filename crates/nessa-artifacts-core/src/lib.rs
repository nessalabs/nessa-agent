#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod folders;
pub mod investigation;
mod links;
mod title;
mod write;

pub use folders::{
    decide_folder_move, decide_name, decide_new_folder, decide_place, levels_held, Arrangement,
    FolderSeen, NameFacts, PlaceFacts,
};
pub use links::{decide_link, decide_release, LinkDecision, LinkFacts, Release, ReleaseFacts};
pub use title::{decide_title, TitleFacts, TitleFrom};
pub use write::{
    decide_write, room_left, Held, Receipt, Refusal, Room, RoomLeft, Standing, Target, WholeWriter,
    WriteAsk, WriteDecision,
};

pub const MAX_VERSIONS: u32 = 200;
pub const MAX_CHAT_LINKS: u64 = 1024;
pub const MAX_FOLDERS: u64 = 1024;
pub const MAX_FOLDER_DEPTH: u32 = 16;
pub const MAX_ARTIFACT_BYTES: u64 = 512 * 1024 * 1024;
pub const MAX_CHAT_BYTES: u64 = 512 * 1024 * 1024;
pub const MAX_OWNER_BYTES: u64 = 64 * 1024 * 1024 * 1024;

#[cfg(kani)]
mod folders_proofs;
#[cfg(kani)]
mod links_proofs;
#[cfg(kani)]
mod title_proofs;
#[cfg(kani)]
mod write_proofs;
