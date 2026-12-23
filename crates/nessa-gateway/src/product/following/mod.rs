mod access;
mod agents;
mod connection;
mod outlet;

#[cfg(test)]
pub(in crate::product) use agents::Agents;
pub(crate) use connection::MOST_ANSWERS_WAITING;
pub(super) use connection::{ConnectionFollows, NoRoom};
