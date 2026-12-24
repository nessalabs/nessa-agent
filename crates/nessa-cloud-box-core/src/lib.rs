#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod life;
mod whose;

#[cfg(kani)]
#[path = "life_proofs.rs"]
mod life_proofs;
#[cfg(kani)]
#[path = "whose_proofs.rs"]
mod whose_proofs;

pub use life::{Answer, Event, Found, Gone, Life, Phase, Refusal, RefusedFor, Why};
pub use whose::{whose, Claims, Saved, Whose};
