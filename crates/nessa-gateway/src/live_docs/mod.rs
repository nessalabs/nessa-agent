mod desk;
#[cfg(test)]
mod tests;
mod wire;

pub use desk::{DocDesk, DocHub, DocOwner, DocSignals, Joined, MAX_JOINED};
pub use wire::{DocSignal, PIECE_BYTES};
