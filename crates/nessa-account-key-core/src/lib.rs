#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod following;
mod joining;
mod letting_in;
mod lock_again;
mod pace;
mod reading;
mod sign_in_door;
mod trust;
mod upkeep;

pub use following::{follows_from, is_skipped, Following, Known, Step};
pub use joining::Joining;
pub use letting_in::{may_answer, LettingIn};
pub use lock_again::{
    copies_out_of_reach, next_lock_again_step, CopyLock, KeyVersionLock, LockAgain, LockAgainStep,
    Wanted,
};
pub use pace::{Ended, Pace, ServicePause};
pub use reading::{read_record, Offered, Reading, Seen};
pub use sign_in_door::SignInDoor;
pub use trust::{trusted_devices, Card, Compared};
pub use upkeep::{new_code_waits, next_upkeep_step, StoredRecovery, Upkeep, UpkeepStep};

#[cfg(kani)]
mod following_proofs;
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
mod sign_in_door_proofs;
#[cfg(kani)]
mod trust_proofs;
#[cfg(kani)]
mod upkeep_proofs;
