mod access;
#[cfg(test)]
mod access_tests;
mod desk;
mod person_keys;
#[cfg(test)]
mod tests;
mod wire;

pub use access::ArtifactAccess;
pub use desk::{
    DocDesk, DocHub, DocOwner, DocSignals, Joined, DOC_EVENT_SLOTS, MAX_JOINED, MAX_UNREAD_BYTES,
};
pub use person_keys::PersonKeys;
pub use wire::{DocSignal, PIECE_BYTES};
