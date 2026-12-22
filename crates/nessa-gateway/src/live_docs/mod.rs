mod desk;
#[cfg(test)]
mod tests;
mod wire;

pub use desk::{
    DocDesk, DocHub, DocOwner, DocSignals, Joined, DOC_EVENT_SLOTS, MAX_JOINED, MAX_UNREAD_BYTES,
};
pub use wire::{DocSignal, PIECE_BYTES};
