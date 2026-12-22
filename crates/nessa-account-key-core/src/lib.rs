#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod joining;
mod letting_in;
mod lock_again;
mod pace;
mod reading;
mod trust;
mod upkeep;

pub use joining::Joining;
pub use letting_in::{may_answer, LettingIn};
pub use lock_again::{
    next_lock_again_step, CopyLock, KeyVersionLock, LockAgain, LockAgainStep, Wanted,
};
pub use pace::{Ended, Pace, ServicePause};
pub use reading::{read_record, Offered, Reading, Seen};
pub use trust::{trusted_devices, Card, Compared};
pub use upkeep::{next_upkeep_step, StoredRecovery, Upkeep, UpkeepStep};

#[cfg(kani)]
mod joining_proofs;
#[cfg(kani)]
mod letting_in_proofs;
#[cfg(kani)]
mod lock_again_proofs;
#[cfg(kani)]
mod pace_proofs;
#[cfg(kani)]
mod reading_proofs;
#[cfg(kani)]
mod trust_proofs;
#[cfg(kani)]
mod upkeep_proofs;
