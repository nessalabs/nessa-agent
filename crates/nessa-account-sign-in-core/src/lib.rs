#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod sign_in_door;

pub use sign_in_door::SignInDoor;

#[cfg(kani)]
mod sign_in_door_proofs;
