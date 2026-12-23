//! Replay-to-live subscriptions on committed records
//! (`docs/design/record-subscriptions.md`). The connection owns each
//! subscription (`connection.rs`); each runs in its own task (`target.rs`),
//! which admits every batch in `authorize_batch` and reads through the same
//! fold a one-shot read uses; its frames reach the connection's one writer
//! through `delivery.rs`. The agent catalog (`agents.subscribe`) is one more
//! target of the same machinery, woken by the paired environments'
//! connection changes rather than by records (`docs/design/auth/peer-gateways.md`,
//! row I10). A project's issues (`issue.subscribe`) are one more, woken by
//! the issues service's per-project wake (`issues.rs`).

mod artifacts;
mod connection;
mod delivery;
mod events;
mod grants;
mod issues;
mod list_feed;
mod target;
mod visible_route;

pub(super) use connection::ConnectionSubscriptions;
#[cfg(test)]
pub(in crate::product) use delivery::{Deadline, Outgoing};
pub(super) use delivery::{SubscriptionDeliveries, SubscriptionFrame};
#[cfg(test)]
pub(in crate::product) use events::read_event;
#[cfg(test)]
pub(in crate::product) use target::Target;
#[cfg(test)]
pub use target::LIST_REREAD_FLOOR;
