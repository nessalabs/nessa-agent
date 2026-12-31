#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod saved_starts;
mod skill_tools;
mod turn_numbers;

pub use saved_starts::over;
pub use skill_tools::{SkillTools, SERVER_NAME};
pub use turn_numbers::{ChatNumbers, Readers, TurnNumbers};

#[cfg(test)]
#[path = "../tests/unit/testing.rs"]
mod testing;
