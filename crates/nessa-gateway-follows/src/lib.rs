#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod application;
#[cfg(feature = "contract-tests")]
pub mod contract_tests;
mod domain;

pub use application::ending::{Ended, Refusal};
pub use application::follows::{Follows, NotOpened, Opening};
pub use application::ports::{Access, Followed, NotRead, Outlet, Woken, Writer, Written};
pub use domain::limits::Limits;
pub use domain::place::{GatewayName, Place};
pub use domain::read::{Read, Row, Then, Told};
